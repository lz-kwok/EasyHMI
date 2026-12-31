// EasyHMI video player for RK3506:
//   FFmpeg software decode (H.264 / MJPEG) -> RGA YUV420P->XRGB8888 + scale
//   -> DRM/KMS dumb buffer double-buffered page flip.
//
// RK3506 has no video VPU; the 2D RGA engine is used for color conversion and
// scaling so the Cortex-A7 cores only run software decoding.
//
// Build (cross): see scripts/build-video-player.sh

#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <poll.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <linux/dma-buf.h>
#include <linux/dma-heap.h>
#include <time.h>
#include <unistd.h>

#include <xf86drm.h>
#include <xf86drmMode.h>

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/error.h>
#include <libavutil/imgutils.h>

#include <rga/im2d.h>
#include <rga/rga.h>

#define DRM_CARD "/dev/dri/card0"
#define INPUT_DEV "/dev/input/event0"

typedef struct {
    uint32_t handle;
    uint32_t fb_id;
    uint32_t pitch;
    uint64_t size;
    void *map;
} dumb_buf_t;

typedef struct {
    const char *path;
    int drm_fd;
    int crtc_id;
    uint32_t connector_id;
    drmModeModeInfo mode;
    drmModeCrtc *old_crtc;
    dumb_buf_t bufs[2];
    int have_bufs;
    int width;
    int height;
    int evfd;
    int loop;
    int touch_exit;
    int sync_playback;
    int threads;
    int max_frames;
    const char *dump_path;
    int dumped;
    int flip_pending;
    int paused;
    double pause_started;
    double paused_total;
    double osd_visible_until;
    int exit_requested;
    int home_requested;
    double duration;
    const char *dump_osd_path;
    const char *dump_paused_path;
    int dumped_osd;
    int paused_dumped;
    // touch gesture state
    int touch_down_state;
    int touch_start_x;
    int touch_start_y;
    int touch_last_x;
    int touch_last_y;
    double touch_start_time;
} player_t;

typedef struct {
    int src_w;
    int src_h;
    int out_x;
    int out_y;
    int out_w;
    int out_h;
    rga_buffer_handle_t src_handle;
    rga_buffer_handle_t dst_handle[2];
    int src_fd;
    int dst_fd[2];
    int ready;
} rga_ctx_t;

static double now_sec(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec + (double)ts.tv_nsec / 1e9;
}

static void sleep_until(double target)
{
    double now = now_sec();
    if (target <= now)
        return;
    double d = target - now;
    struct timespec ts;
    ts.tv_sec = (time_t)d;
    ts.tv_nsec = (long)((d - (double)ts.tv_sec) * 1e9);
    while (nanosleep(&ts, &ts) == -1 && errno == EINTR)
        ;
}

static const char *av_err(int err, char *buf, size_t n)
{
    av_strerror(err, buf, n);
    return buf;
}

/* ------------------------------------------------------------------ */
/* DRM                                                                 */
/* ------------------------------------------------------------------ */

static int create_dumb(int fd, int w, int h, dumb_buf_t *b)
{
    memset(b, 0, sizeof(*b));
    struct drm_mode_create_dumb req;
    memset(&req, 0, sizeof(req));
    req.width = (uint32_t)w;
    req.height = (uint32_t)h;
    req.bpp = 32;
    if (drmIoctl(fd, DRM_IOCTL_MODE_CREATE_DUMB, &req) < 0) {
        fprintf(stderr, "CREATE_DUMB failed: %s\n", strerror(errno));
        return -1;
    }
    b->handle = req.handle;
    b->pitch = req.pitch;
    b->size = req.size;
    if (drmModeAddFB(fd, (uint32_t)w, (uint32_t)h, 24, 32, req.pitch,
                     req.handle, &b->fb_id) != 0) {
        fprintf(stderr, "AddFB failed: %s\n", strerror(errno));
        return -1;
    }
    struct drm_mode_map_dumb mreq;
    memset(&mreq, 0, sizeof(mreq));
    mreq.handle = req.handle;
    if (drmIoctl(fd, DRM_IOCTL_MODE_MAP_DUMB, &mreq) < 0) {
        fprintf(stderr, "MAP_DUMB failed: %s\n", strerror(errno));
        return -1;
    }
    b->map = mmap(NULL, req.size, PROT_READ | PROT_WRITE, MAP_SHARED, fd,
                  (off_t)mreq.offset);
    if (b->map == MAP_FAILED) {
        fprintf(stderr, "mmap dumb buffer failed: %s\n", strerror(errno));
        b->map = NULL;
        return -1;
    }
    memset(b->map, 0, b->size);
    return 0;
}

static void destroy_dumb(int fd, dumb_buf_t *b)
{
    if (b->map && b->map != MAP_FAILED)
        munmap(b->map, b->size);
    if (b->fb_id)
        drmModeRmFB(fd, b->fb_id);
    if (b->handle) {
        struct drm_mode_destroy_dumb req;
        memset(&req, 0, sizeof(req));
        req.handle = b->handle;
        drmIoctl(fd, DRM_IOCTL_MODE_DESTROY_DUMB, &req);
    }
    memset(b, 0, sizeof(*b));
}

static int drm_setup(player_t *p)
{
    int fd = open(DRM_CARD, O_RDWR | O_CLOEXEC);
    if (fd < 0) {
        fprintf(stderr, "open %s failed: %s\n", DRM_CARD, strerror(errno));
        return -1;
    }
    p->drm_fd = fd;
    drmModeRes *res = drmModeGetResources(fd);
    if (!res) {
        fprintf(stderr, "drmModeGetResources failed: %s\n", strerror(errno));
        return -1;
    }
    drmModeConnector *conn = NULL;
    for (int i = 0; i < res->count_connectors; i++) {
        drmModeConnector *c = drmModeGetConnector(fd, res->connectors[i]);
        if (!c)
            continue;
        if (c->connection == DRM_MODE_CONNECTED && c->count_modes > 0) {
            conn = c;
            p->mode = c->modes[0];
            break;
        }
        drmModeFreeConnector(c);
    }
    if (!conn) {
        fprintf(stderr, "no connected DRM connector with modes\n");
        drmModeFreeResources(res);
        return -1;
    }
    p->connector_id = conn->connector_id;
    p->width = (int)p->mode.hdisplay;
    p->height = (int)p->mode.vdisplay;

    uint32_t crtc_id = 0;
    if (conn->encoder_id) {
        drmModeEncoder *enc = drmModeGetEncoder(fd, conn->encoder_id);
        if (enc) {
            if (enc->crtc_id)
                crtc_id = enc->crtc_id;
            if (!crtc_id) {
                for (int i = 0; i < 32; i++) {
                    if ((enc->possible_crtcs & (1u << i)) && i < res->count_crtcs) {
                        crtc_id = res->crtcs[i];
                        break;
                    }
                }
            }
            drmModeFreeEncoder(enc);
        }
    }
    if (!crtc_id && res->count_crtcs > 0)
        crtc_id = res->crtcs[0];
    p->crtc_id = (int)crtc_id;
    p->old_crtc = drmModeGetCrtc(fd, crtc_id);

    if (create_dumb(fd, p->width, p->height, &p->bufs[0]) != 0 ||
        create_dumb(fd, p->width, p->height, &p->bufs[1]) != 0) {
        drmModeFreeConnector(conn);
        drmModeFreeResources(res);
        return -1;
    }
    p->have_bufs = 1;

    if (drmModeSetCrtc(fd, crtc_id, p->bufs[0].fb_id, 0, 0,
                       &p->connector_id, 1, &p->mode) != 0) {
        fprintf(stderr, "drmModeSetCrtc failed: %s\n", strerror(errno));
        drmModeFreeConnector(conn);
        drmModeFreeResources(res);
        return -1;
    }
    printf("PLAYER_DRM: %dx%d crtc=%u connector=%u dumb_pitch=%u\n",
           p->width, p->height, crtc_id, p->connector_id, p->bufs[0].pitch);
    drmModeFreeConnector(conn);
    drmModeFreeResources(res);
    return 0;
}

static int drm_wait_flip(int fd)
{
    struct pollfd pfd = { .fd = fd, .events = POLLIN };
    int pr = poll(&pfd, 1, 500);
    if (pr <= 0) {
        fprintf(stderr, "page flip poll timeout\n");
        return -1;
    }
    char buf[1024];
    ssize_t n = read(fd, buf, sizeof(buf));
    if (n <= 0) {
        fprintf(stderr, "page flip event read failed: %s\n", strerror(errno));
        return -1;
    }
    return 0;
}

static int drm_present_async(player_t *p, int index)
{
    if (drmModePageFlip(p->drm_fd, (uint32_t)p->crtc_id, p->bufs[index].fb_id,
                        DRM_MODE_PAGE_FLIP_EVENT, NULL) != 0) {
        fprintf(stderr, "drmModePageFlip failed: %s\n", strerror(errno));
        return -1;
    }
    p->flip_pending = 1;
    return 0;
}

/// Wait for the previous page flip. Called just before RGA writes into the
/// buffer that was the front buffer, so vblank waiting overlaps with decoding
/// the next frame.
static int drm_wait_pending(player_t *p)
{
    if (!p->flip_pending)
        return 0;
    if (drm_wait_flip(p->drm_fd) != 0)
        return -1;
    p->flip_pending = 0;
    return 0;
}

static void drm_teardown(player_t *p)
{
    if (p->drm_fd < 0)
        return;
    if (p->flip_pending)
        (void)drm_wait_pending(p);
    if (p->old_crtc && p->old_crtc->buffer_id && p->old_crtc->mode_valid) {
        uint32_t conn_id = p->connector_id;
        if (drmModeSetCrtc(p->drm_fd, p->old_crtc->crtc_id,
                           p->old_crtc->buffer_id, p->old_crtc->x,
                           p->old_crtc->y, &conn_id, 1,
                           &p->old_crtc->mode) == 0)
            printf("PLAYER_DRM: original CRTC restored\n");
    }
    if (p->have_bufs) {
        destroy_dumb(p->drm_fd, &p->bufs[0]);
        destroy_dumb(p->drm_fd, &p->bufs[1]);
        p->have_bufs = 0;
    }
    if (p->old_crtc) {
        drmModeFreeCrtc(p->old_crtc);
        p->old_crtc = NULL;
    }
    close(p->drm_fd);
    p->drm_fd = -1;
}

/* ------------------------------------------------------------------ */
/* CMA dma-buf source buffer (RGA on RK3506 has no IOMMU)              */
/* ------------------------------------------------------------------ */

static int alloc_cma_buffer(size_t size, int *fd_out, void **map_out)
{
    int heap = open("/dev/dma_heap/linux,cma", O_RDWR | O_CLOEXEC);
    if (heap < 0) {
        fprintf(stderr, "open /dev/dma_heap/linux,cma failed: %s\n", strerror(errno));
        return -1;
    }
    struct dma_heap_allocation_data req;
    memset(&req, 0, sizeof(req));
    req.len = (uint64_t)size;
    req.fd_flags = O_RDWR | O_CLOEXEC;
    req.heap_flags = 0;
    if (ioctl(heap, DMA_HEAP_IOCTL_ALLOC, &req) < 0) {
        fprintf(stderr, "DMA_HEAP_IOCTL_ALLOC failed: %s\n", strerror(errno));
        close(heap);
        return -1;
    }
    close(heap);
    void *map = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, (int)req.fd, 0);
    if (map == MAP_FAILED) {
        fprintf(stderr, "mmap cma buffer failed: %s\n", strerror(errno));
        close((int)req.fd);
        return -1;
    }
    *fd_out = (int)req.fd;
    *map_out = map;
    return 0;
}

static void dma_buf_sync(int fd, unsigned flags)
{
    struct dma_buf_sync sync;
    sync.flags = flags;
    if (ioctl(fd, DMA_BUF_IOCTL_SYNC, &sync) < 0 && errno != EINVAL) {
        // Not fatal on exporters that do not require explicit CPU sync.
    }
}

/* ------------------------------------------------------------------ */
/* RGA: YUV420P (contiguous 3-plane) -> XRGB8888 + letterbox scale     */
/* ------------------------------------------------------------------ */

static int rga_init(rga_ctx_t *r, player_t *p, int sw, int sh, int src_fd)
{
    memset(r, 0, sizeof(*r));
    r->src_fd = src_fd;
    r->dst_fd[0] = -1;
    r->dst_fd[1] = -1;
    r->src_w = sw;
    r->src_h = sh;
    double src_aspect = (double)sw / (double)sh;
    double dst_aspect = (double)p->width / (double)p->height;
    if (src_aspect > dst_aspect) {
        r->out_w = p->width;
        r->out_h = (int)((double)p->width / src_aspect + 0.5);
        r->out_x = 0;
        r->out_y = (p->height - r->out_h) / 2;
    } else {
        r->out_h = p->height;
        r->out_w = (int)((double)p->height * src_aspect + 0.5);
        r->out_x = (p->width - r->out_w) / 2;
        r->out_y = 0;
    }
    if (r->out_w & 1)
        r->out_w--;
    if (r->out_h & 1)
        r->out_h--;
    if (r->out_w < 2 || r->out_h < 2) {
        fprintf(stderr, "invalid RGA output rect\n");
        return -1;
    }
    im_handle_param_t sp = { .width = (uint32_t)sw, .height = (uint32_t)sh,
                             .format = (uint32_t)RK_FORMAT_YCbCr_420_P };
    r->src_handle = importbuffer_fd(src_fd, &sp);
    if (!r->src_handle) {
        fprintf(stderr, "RGA importbuffer_fd(src) failed\n");
        return -1;
    }
    im_handle_param_t dp = { .width = (uint32_t)p->width, .height = (uint32_t)p->height,
                             .format = (uint32_t)RK_FORMAT_BGRA_8888 };
    for (int i = 0; i < 2; i++) {
        if (drmPrimeHandleToFD(p->drm_fd, p->bufs[i].handle, DRM_CLOEXEC,
                               &r->dst_fd[i]) != 0) {
            fprintf(stderr, "drmPrimeHandleToFD(dst%d) failed: %s\n", i, strerror(errno));
            releasebuffer_handle(r->src_handle);
            for (int j = 0; j < i; j++) {
                releasebuffer_handle(r->dst_handle[j]);
                close(r->dst_fd[j]);
            }
            memset(r, 0, sizeof(*r));
            return -1;
        }
        r->dst_handle[i] = importbuffer_fd(r->dst_fd[i], &dp);
        if (!r->dst_handle[i]) {
            fprintf(stderr, "RGA importbuffer_fd(dst%d) failed\n", i);
            close(r->dst_fd[i]);
            releasebuffer_handle(r->src_handle);
            for (int j = 0; j < i; j++) {
                releasebuffer_handle(r->dst_handle[j]);
                close(r->dst_fd[j]);
            }
            memset(r, 0, sizeof(*r));
            return -1;
        }
    }
    r->ready = 1;
    printf("PLAYER_RGA: src=%dx%d(CMA fd) dst=%d,%d %dx%d(dumb fd) format=BGRA8888\n",
           sw, sh, r->out_x, r->out_y, r->out_w, r->out_h);
    return 0;
}

static void rga_deinit(rga_ctx_t *r)
{
    if (!r->ready)
        return;
    releasebuffer_handle(r->src_handle);
    for (int i = 0; i < 2; i++) {
        releasebuffer_handle(r->dst_handle[i]);
        if (r->dst_fd[i] >= 0)
            close(r->dst_fd[i]);
    }
    memset(r, 0, sizeof(*r));
}

static IM_STATUS rga_blit_ex(rga_ctx_t *r, int dst_index, int dst_w, int dst_h,
                             int full_range, int bt709)
{
    rga_buffer_t src = wrapbuffer_handle_t(
        r->src_handle, r->src_w, r->src_h, r->src_w, r->src_h,
        RK_FORMAT_YCbCr_420_P);
    rga_buffer_t dst = wrapbuffer_handle_t(
        r->dst_handle[dst_index], dst_w, dst_h, dst_w, dst_h,
        RK_FORMAT_BGRA_8888);
    src.color_space_mode = full_range ? IM_YUV_TO_RGB_BT601_FULL
                                       : (bt709 ? IM_YUV_TO_RGB_BT709_LIMIT
                                                : IM_YUV_TO_RGB_BT601_LIMIT);
    rga_buffer_t pat;
    memset(&pat, 0, sizeof(pat));
    im_rect srect = { 0, 0, r->src_w, r->src_h };
    im_rect drect = { r->out_x, r->out_y, r->out_w, r->out_h };
    im_rect prect = { 0, 0, 0, 0 };
    return improcess(src, dst, pat, srect, drect, prect, IM_SYNC);
}

static void yuv420p_pack(const AVFrame *f, uint8_t *dst, int w, int h)
{
    size_t ysz = (size_t)w * (size_t)h;
    size_t csz = (size_t)(w / 2) * (size_t)(h / 2);
    uint8_t *Y = dst;
    uint8_t *U = dst + ysz;
    uint8_t *V = U + csz;
    for (int y = 0; y < h; y++)
        memcpy(Y + (size_t)y * w, f->data[0] + (size_t)y * f->linesize[0], (size_t)w);
    for (int y = 0; y < h / 2; y++) {
        memcpy(U + (size_t)y * (w / 2), f->data[1] + (size_t)y * f->linesize[1], (size_t)(w / 2));
        memcpy(V + (size_t)y * (w / 2), f->data[2] + (size_t)y * f->linesize[2], (size_t)(w / 2));
    }
}

/* ------------------------------------------------------------------ */
/* Touch controls + on-screen display (pause / play / back)            */
/* ------------------------------------------------------------------ */

static uint32_t osd_blend(uint32_t dst, uint32_t rgb, int alpha)
{
    if (alpha <= 0)
        return dst;
    if (alpha >= 255)
        return rgb & 0x00FFFFFFu;
    int dr = (dst >> 16) & 0xff, dg = (dst >> 8) & 0xff, db = dst & 0xff;
    int sr = (rgb >> 16) & 0xff, sg = (rgb >> 8) & 0xff, sb = rgb & 0xff;
    int r = (sr * alpha + dr * (255 - alpha)) / 255;
    int g = (sg * alpha + dg * (255 - alpha)) / 255;
    int b = (sb * alpha + db * (255 - alpha)) / 255;
    return ((uint32_t)r << 16) | ((uint32_t)g << 8) | (uint32_t)b;
}

static void osd_px(uint32_t *fb, int stride, int w, int h, int x, int y,
                   uint32_t rgb, int alpha)
{
    if (x < 0 || y < 0 || x >= w || y >= h)
        return;
    uint32_t *p = &fb[(size_t)y * stride + x];
    *p = osd_blend(*p, rgb, alpha);
}

static void osd_rect(uint32_t *fb, int stride, int w, int h,
                     int x, int y, int rw, int rh, uint32_t rgb, int alpha)
{
    if (rw <= 0 || rh <= 0)
        return;
    int x0 = x < 0 ? 0 : x;
    int y0 = y < 0 ? 0 : y;
    int x1 = x + rw > w ? w : x + rw;
    int y1 = y + rh > h ? h : y + rh;
    for (int yy = y0; yy < y1; yy++) {
        uint32_t *row = &fb[(size_t)yy * stride];
        for (int xx = x0; xx < x1; xx++)
            row[xx] = osd_blend(row[xx], rgb, alpha);
    }
}

static void osd_circle(uint32_t *fb, int stride, int w, int h,
                       int cx, int cy, int r, uint32_t rgb, int alpha)
{
    for (int yy = cy - r; yy <= cy + r; yy++) {
        for (int xx = cx - r; xx <= cx + r; xx++) {
            int dx = xx - cx, dy = yy - cy;
            if (dx * dx + dy * dy <= r * r)
                osd_px(fb, stride, w, h, xx, yy, rgb, alpha);
        }
    }
}

static void osd_pill(uint32_t *fb, int stride, int w, int h,
                     int x, int y, int rw, int rh, uint32_t rgb, int alpha)
{
    int r = rh / 2;
    osd_rect(fb, stride, w, h, x + r, y, rw - 2 * r, rh, rgb, alpha);
    osd_circle(fb, stride, w, h, x + r, y + r, r, rgb, alpha);
    osd_circle(fb, stride, w, h, x + rw - r, y + r, r, rgb, alpha);
}

static void osd_triangle(uint32_t *fb, int stride, int w, int h,
                         int x0, int y0, int x1, int y1, int x2, int y2,
                         uint32_t rgb, int alpha)
{
    int miny = y0 < y1 ? y0 : y1;
    if (y2 < miny) miny = y2;
    int maxy = y0 > y1 ? y0 : y1;
    if (y2 > maxy) maxy = y2;
    int minx = x0 < x1 ? x0 : x1;
    if (x2 < minx) minx = x2;
    int maxx = x0 > x1 ? x0 : x1;
    if (x2 > maxx) maxx = x2;
    for (int y = miny; y <= maxy; y++) {
        for (int x = minx; x <= maxx; x++) {
            int d1 = (x - x1) * (y0 - y1) - (x0 - x1) * (y - y1);
            int d2 = (x - x2) * (y1 - y2) - (x1 - x2) * (y - y2);
            int d3 = (x - x0) * (y2 - y0) - (x2 - x0) * (y - y0);
            int neg = (d1 < 0) || (d2 < 0) || (d3 < 0);
            int pos = (d1 > 0) || (d2 > 0) || (d3 > 0);
            if (!(neg && pos))
                osd_px(fb, stride, w, h, x, y, rgb, alpha);
        }
    }
}

static const uint8_t *osd_glyph(char c)
{
    static const uint8_t g_space[7] = {0, 0, 0, 0, 0, 0, 0};
    static const uint8_t g0[7] = {0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E};
    static const uint8_t g1[7] = {0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E};
    static const uint8_t g2[7] = {0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F};
    static const uint8_t g3[7] = {0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E};
    static const uint8_t g4[7] = {0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02};
    static const uint8_t g5[7] = {0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E};
    static const uint8_t g6[7] = {0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E};
    static const uint8_t g7[7] = {0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08};
    static const uint8_t g8[7] = {0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E};
    static const uint8_t g9[7] = {0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C};
    static const uint8_t g_colon[7] = {0, 0x04, 0x04, 0, 0x04, 0x04, 0};
    static const uint8_t g_slash[7] = {0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10};
    static const uint8_t gA[7] = {0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11};
    static const uint8_t gB[7] = {0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E};
    static const uint8_t gC[7] = {0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E};
    static const uint8_t gD[7] = {0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E};
    static const uint8_t gE[7] = {0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F};
    static const uint8_t gK[7] = {0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11};
    static const uint8_t gP[7] = {0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10};
    static const uint8_t gS[7] = {0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E};
    static const uint8_t gU[7] = {0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E};
    switch (c) {
        case '0': return g0;
        case '1': return g1;
        case '2': return g2;
        case '3': return g3;
        case '4': return g4;
        case '5': return g5;
        case '6': return g6;
        case '7': return g7;
        case '8': return g8;
        case '9': return g9;
        case ':': return g_colon;
        case '/': return g_slash;
        case 'A': return gA;
        case 'B': return gB;
        case 'C': return gC;
        case 'D': return gD;
        case 'E': return gE;
        case 'K': return gK;
        case 'P': return gP;
        case 'S': return gS;
        case 'U': return gU;
        default: return g_space;
    }
}

static int osd_text_width(const char *text, int scale)
{
    int n = (int)strlen(text);
    return n > 0 ? n * 6 * scale - scale : 0;
}

static void osd_text(uint32_t *fb, int stride, int w, int h,
                     const char *text, int x, int y, int scale,
                     uint32_t rgb, int alpha)
{
    int cx = x;
    for (const char *c = text; *c; c++) {
        const uint8_t *g = osd_glyph(*c);
        for (int row = 0; row < 7; row++) {
            for (int col = 0; col < 5; col++) {
                if (g[row] & (1u << (4 - col)))
                    osd_rect(fb, stride, w, h, cx + col * scale, y + row * scale,
                             scale, scale, rgb, alpha);
            }
        }
        cx += 6 * scale;
    }
}

static void osd_text_right(uint32_t *fb, int stride, int w, int h,
                           const char *text, int x_right, int y, int scale,
                           uint32_t rgb, int alpha)
{
    int tw = osd_text_width(text, scale);
    osd_text(fb, stride, w, h, text, x_right - tw, y, scale, rgb, alpha);
}

static void format_mmss(char *out, size_t n, double seconds)
{
    if (seconds < 0.0)
        seconds = 0.0;
    int total = (int)(seconds + 0.5);
    int minutes = total / 60;
    int secs = total % 60;
    if (minutes > 99)
        minutes = 99;
    snprintf(out, n, "%02d:%02d", minutes, secs);
}

static void draw_osd(player_t *p, int buf_index, int paused, double elapsed,
                     double duration)
{
    int w = p->width, h = p->height;
    int stride = (int)(p->bufs[buf_index].pitch / 4);
    uint32_t *fb = (uint32_t *)p->bufs[buf_index].map;
    int bar_h = 80;
    int bar_y = h - bar_h;
    int cy = bar_y + 44;

    // Bottom scrim + progress bar.
    osd_rect(fb, stride, w, h, 0, bar_y, w, bar_h, 0x000000, 155);
    osd_rect(fb, stride, w, h, 0, bar_y, w, 1, 0xFFFFFF, 55);
    int px0 = 32, px1 = w - 32, py = bar_y + 12;
    osd_rect(fb, stride, w, h, px0, py, px1 - px0, 4, 0xFFFFFF, 60);
    double progress = duration > 0.0 ? elapsed / duration : 0.0;
    if (progress < 0.0) progress = 0.0;
    if (progress > 1.0) progress = 1.0;
    int fill = (int)((double)(px1 - px0) * progress);
    if (fill > 0)
        osd_rect(fb, stride, w, h, px0, py, fill, 4, 0x4FC3F7, 255);
    osd_circle(fb, stride, w, h, px0 + fill, py + 2, 5, 0x4FC3F7, 255);

    // Back pill (left) and HOME pill (return directly to desktop).
    osd_pill(fb, stride, w, h, 24, cy - 20, 128, 40, 0xFFFFFF, 38);
    osd_triangle(fb, stride, w, h, 46, cy, 60, cy - 10, 60, cy + 10,
                 0xFFFFFF, 250);
    osd_text(fb, stride, w, h, "BACK", 69, cy - 7, 2, 0xFFFFFF, 250);
    osd_pill(fb, stride, w, h, 166, cy - 20, 116, 40, 0xFFFFFF, 38);
    osd_text(fb, stride, w, h, "HOME", 197, cy - 7, 2, 0xFFFFFF, 250);

    // Center pause / play button.
    int cx = w / 2;
    osd_circle(fb, stride, w, h, cx, cy, 28, 0x2F80ED, 255);
    osd_circle(fb, stride, w, h, cx, cy, 26, 0x4C9AFF, 255);
    if (paused) {
        osd_triangle(fb, stride, w, h, cx + 10, cy, cx - 8, cy - 12,
                     cx - 8, cy + 12, 0xFFFFFF, 255);
    } else {
        osd_rect(fb, stride, w, h, cx - 8, cy - 12, 6, 24, 0xFFFFFF, 255);
        osd_rect(fb, stride, w, h, cx + 3, cy - 12, 6, 24, 0xFFFFFF, 255);
    }

    // Time label (right): current / total.
    char cur[16], tot[16], label[40];
    format_mmss(cur, sizeof(cur), elapsed);
    format_mmss(tot, sizeof(tot), duration);
    snprintf(label, sizeof(label), "%s / %s", cur, tot);
    osd_text_right(fb, stride, w, h, label, w - 28, cy - 7, 2, 0xFFFFFF, 250);

    // Paused badge near the top center.
    if (paused) {
        int bw = 192, bh = 38, bx = cx - bw / 2, by = 28;
        osd_pill(fb, stride, w, h, bx, by, bw, bh, 0x000000, 165);
        osd_rect(fb, stride, w, h, bx + 26, by + 11, 6, 16, 0xFFFFFF, 255);
        osd_rect(fb, stride, w, h, bx + 36, by + 11, 6, 16, 0xFFFFFF, 255);
        osd_text(fb, stride, w, h, "PAUSED", bx + 56, by + 12, 2,
                 0xFFFFFF, 255);
    }
}

static void handle_tap(player_t *p, int x, int y)
{
    if (x < 0) x = 0;
    if (y < 0) y = 0;
    if (x >= p->width) x = p->width - 1;
    if (y >= p->height) y = p->height - 1;
    double now = now_sec();
    if (p->touch_exit) {
        p->exit_requested = 1;
        return;
    }
    // If OSD is hidden while playing, first tap only reveals it.
    if (!p->paused && now >= p->osd_visible_until) {
        p->osd_visible_until = now + 3.0;
        return;
    }
    p->osd_visible_until = now + 3.0;
    // Back pill: x 24..152, HOME pill: x 166..282 in bottom bar.
    int bar_cy = p->height - 36;
    if (x >= 24 && x <= 152 && y >= bar_cy - 28 && y <= bar_cy + 28) {
        p->exit_requested = 1;
        return;
    }
    if (x >= 166 && x <= 282 && y >= bar_cy - 28 && y <= bar_cy + 28) {
        p->home_requested = 1;
        p->exit_requested = 1;
        return;
    }
    int dx = x - p->width / 2;
    int dy = y - bar_cy;
    if (dx * dx + dy * dy <= 44 * 44) {
        p->paused = !p->paused;
        if (p->paused) {
            p->pause_started = now;
        } else {
            p->paused_total += now - p->pause_started;
            p->osd_visible_until = now + 3.0;
        }
    }
}

static void poll_touch(player_t *p)
{
    if (p->evfd < 0)
        return;
    struct input_event evs[64];
    for (;;) {
        ssize_t r = read(p->evfd, evs, sizeof(evs));
        if (r <= 0)
            break;
        int n = (int)(r / (ssize_t)sizeof(struct input_event));
        for (int i = 0; i < n; i++) {
            struct input_event *e = &evs[i];
            int has_state = 0;
            int new_state = p->touch_down_state;
            if (e->type == EV_ABS) {
                if (e->code == ABS_X || e->code == ABS_MT_POSITION_X) {
                    p->touch_last_x = e->value;
                    continue;
                }
                if (e->code == ABS_Y || e->code == ABS_MT_POSITION_Y) {
                    p->touch_last_y = e->value;
                    continue;
                }
                if (e->code == ABS_MT_TRACKING_ID) {
                    new_state = e->value >= 0;
                    has_state = 1;
                }
            } else if (e->type == EV_KEY && e->code == BTN_TOUCH) {
                new_state = e->value != 0;
                has_state = 1;
            }
            if (!has_state)
                continue;
            if (new_state && !p->touch_down_state) {
                p->touch_down_state = 1;
                p->touch_start_x = p->touch_last_x;
                p->touch_start_y = p->touch_last_y;
                p->touch_start_time = now_sec();
            } else if (!new_state && p->touch_down_state) {
                p->touch_down_state = 0;
                int dx = p->touch_last_x - p->touch_start_x;
                int dy = p->touch_last_y - p->touch_start_y;
                if (dx < 0) dx = -dx;
                if (dy < 0) dy = -dy;
                double dur = now_sec() - p->touch_start_time;
                if (dx <= 24 && dy <= 24 && dur < 1.5)
                    handle_tap(p, p->touch_last_x, p->touch_last_y);
            }
        }
    }
}

/* ------------------------------------------------------------------ */
/* File auto-discovery                                                 */
/* ------------------------------------------------------------------ */

static int has_video_ext(const char *name)
{
    static const char *exts[] = {
        ".mp4", ".m4v", ".mov", ".mkv", ".avi", ".mjpeg", ".mjpg", ".mjpeg", ".h264", NULL
    };
    const char *dot = strrchr(name, '.');
    if (!dot)
        return 0;
    for (int i = 0; exts[i]; i++) {
        if (strcasecmp(dot, exts[i]) == 0)
            return 1;
    }
    return 0;
}

static int cmp_str(const void *a, const void *b)
{
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}

static int discover_video(char *out, size_t out_n)
{
    static const char *dirs[] = { "/mnt/sdcard/video", "/mnt/sdcard", NULL };
    for (int d = 0; dirs[d]; d++) {
        DIR *dir = opendir(dirs[d]);
        if (!dir)
            continue;
        char *names[256];
        int count = 0;
        struct dirent *de;
        while ((de = readdir(dir)) != NULL && count < 256) {
            if (de->d_name[0] == '.')
                continue;
            if (!has_video_ext(de->d_name))
                continue;
            names[count] = strdup(de->d_name);
            if (names[count])
                count++;
        }
        closedir(dir);
        if (count == 0)
            continue;
        qsort(names, (size_t)count, sizeof(names[0]), cmp_str);
        snprintf(out, out_n, "%s/%s", dirs[d], names[0]);
        for (int i = 0; i < count; i++)
            free(names[i]);
        return 0;
    }
    return -1;
}

/* ------------------------------------------------------------------ */
/* Playback                                                            */
/* ------------------------------------------------------------------ */

typedef struct {
    long long frames_decoded;
    long long frames_displayed;
    long long frames_dropped;
    double rga_total_s;
    double flip_total_s;
    double rga_max_s;
    double flip_max_s;
} play_stats_t;

typedef struct {
    AVFormatContext *fmt;
    AVCodecContext *dec;
    AVPacket *pkt;
    AVFrame *frame;
    int video_idx;
    double fps;
    double tb;
    uint8_t *yuv_buf;
    rga_ctx_t rga;
    int next_buf;
    double wall_start;
    double pts_base;
    int64_t last_pts;
    int have_base;
    int stop;
    int sync_playback;
} decode_ctx_t;

static void print_stats(const decode_ctx_t *d, const player_t *p, const play_stats_t *st,
                        double elapsed, const char *codec_name, int sw, int sh)
{
    double fps = elapsed > 0.0 ? (double)st->frames_displayed / elapsed : 0.0;
    long long denom = st->frames_displayed > 0 ? st->frames_displayed : 1;
    printf("PLAYER_SUMMARY: file=%s codec=%s %dx%d target_fps=%.2f "
           "decoded=%lld displayed=%lld dropped=%lld elapsed_ms=%.1f avg_fps=%.2f "
           "rga_avg_ms=%.2f rga_max_ms=%.2f flip_avg_ms=%.2f flip_max_ms=%.2f paused_ms=%.0f\n",
           d->fmt->url ? d->fmt->url : "-", codec_name, sw, sh, d->fps,
           st->frames_decoded, st->frames_displayed, st->frames_dropped,
           elapsed * 1000.0, fps,
           st->rga_total_s * 1000.0 / (double)denom,
           st->rga_max_s * 1000.0,
           st->flip_total_s * 1000.0 / (double)denom,
           st->flip_max_s * 1000.0,
           p->paused_total * 1000.0);
    fflush(stdout);
}

static int dump_xrgb_ppm(const player_t *p, int buf_index, const char *path)
{
    const dumb_buf_t *b = &p->bufs[buf_index];
    FILE *f = fopen(path, "wb");
    if (!f) {
        fprintf(stderr, "open dump %s failed: %s\n", path, strerror(errno));
        return -1;
    }
    fprintf(f, "P6\n%d %d\n255\n", p->width, p->height);
    for (int y = 0; y < p->height; y++) {
        const uint32_t *row = (const uint32_t *)((const uint8_t *)b->map +
                                                 (size_t)y * b->pitch);
        for (int x = 0; x < p->width; x++) {
            uint32_t px = row[x];
            unsigned char rgb[3] = {
                (unsigned char)((px >> 16) & 0xff),
                (unsigned char)((px >> 8) & 0xff),
                (unsigned char)(px & 0xff),
            };
            fwrite(rgb, 1, 3, f);
        }
    }
    fclose(f);
    printf("PLAYER_DUMP: %s\n", path);
    return 0;
}

// The real per-frame path lives here; kept separate so geometry stays explicit.
static int display_frame(decode_ctx_t *d, player_t *p, AVFrame *frame,
                         play_stats_t *st, int sw, int sh)
{
    if (frame->format != AV_PIX_FMT_YUV420P && frame->format != AV_PIX_FMT_YUVJ420P) {
        fprintf(stderr, "unsupported pixel format %d (need yuv420p/yuvj420p)\n", frame->format);
        return -1;
    }
    if (frame->width != sw || frame->height != sh) {
        fprintf(stderr, "frame size changed to %dx%d (expected %dx%d)\n",
                frame->width, frame->height, sw, sh);
        return -1;
    }
    int64_t pts = frame->best_effort_timestamp;
    if (pts == AV_NOPTS_VALUE)
        pts = frame->pts;
    double t = (pts != AV_NOPTS_VALUE)
                   ? (double)pts * d->tb
                   : (double)st->frames_decoded / (d->fps > 0.0 ? d->fps : 30.0);
    if (!d->have_base) {
        d->have_base = 1;
        d->pts_base = t;
        d->wall_start = now_sec();
    }
    double frame_interval = d->fps > 0.0 ? 1.0 / d->fps : 1.0 / 30.0;

    poll_touch(p);
    if (p->exit_requested) {
        d->stop = 1;
        return 0;
    }

    if (d->sync_playback && !p->paused) {
        double due = d->wall_start + (t - d->pts_base) + p->paused_total;
        double now = now_sec();
        if (due > now + 0.002)
            sleep_until(due);
        now = now_sec();
        if (now > due + frame_interval * 1.5) {
            st->frames_dropped++;
            return 0;
        }
    }

    dma_buf_sync(d->rga.src_fd, DMA_BUF_SYNC_START | DMA_BUF_SYNC_WRITE);
    yuv420p_pack(frame, d->yuv_buf, sw, sh);
    dma_buf_sync(d->rga.src_fd, DMA_BUF_SYNC_END | DMA_BUF_SYNC_WRITE);

    // Wait for the previous flip now that the next frame is decoded; any
    // remaining vblank wait is overlapped with decode/pack work.
    double tw0 = now_sec();
    if (drm_wait_pending(p) != 0)
        return -1;
    double tw = now_sec() - tw0;
    st->flip_total_s += tw;
    if (tw > st->flip_max_s)
        st->flip_max_s = tw;

    double t0 = now_sec();
    int full_range = frame->format == AV_PIX_FMT_YUVJ420P || frame->color_range == AVCOL_RANGE_JPEG;
    int bt709 = frame->colorspace == AVCOL_SPC_BT709;
    IM_STATUS rst = rga_blit_ex(&d->rga, d->next_buf, p->width, p->height, full_range, bt709);
    double tr = now_sec() - t0;
    if (rst != IM_STATUS_SUCCESS) {
        fprintf(stderr, "RGA improcess failed: status=%d (%s)\n", (int)rst,
                rst > 0 ? "success" : "error");
        return -1;
    }
    st->rga_total_s += tr;
    if (tr > st->rga_max_s)
        st->rga_max_s = tr;

    if (p->dump_path && !p->dumped) {
        dump_xrgb_ppm(p, d->next_buf, p->dump_path);
        p->dumped = 1;
    }

    double now = now_sec();
    if (p->paused || now < p->osd_visible_until) {
        double media_t = t - d->pts_base;
        if (media_t < 0.0)
            media_t = 0.0;
        draw_osd(p, d->next_buf, p->paused, media_t, p->duration);
        if (!p->paused && p->dump_osd_path && !p->dumped_osd) {
            dump_xrgb_ppm(p, d->next_buf, p->dump_osd_path);
            p->dumped_osd = 1;
        }
        if (p->paused && p->dump_paused_path && !p->paused_dumped) {
            dump_xrgb_ppm(p, d->next_buf, p->dump_paused_path);
            p->paused_dumped = 1;
        }
    }

    if (drm_present_async(p, d->next_buf) != 0)
        return -1;
    d->next_buf ^= 1;
    st->frames_displayed++;

    if (p->paused) {
        while (p->paused && !p->exit_requested) {
            if (p->evfd >= 0) {
                struct pollfd pfd = { .fd = p->evfd, .events = POLLIN };
                poll(&pfd, 1, 15);
            } else {
                sleep_until(now_sec() + 0.02);
            }
            poll_touch(p);
        }
        if (p->exit_requested)
            d->stop = 1;
    }
    return 0;
}

static int decode_loop(decode_ctx_t *d, player_t *p, play_stats_t *st,
                       int sw, int sh)
{
    d->have_base = 0;
    d->stop = 0;
    for (;;) {
        int ret = av_read_frame(d->fmt, d->pkt);
        int eof = 0;
        if (ret < 0) {
            avcodec_send_packet(d->dec, NULL);
            eof = 1;
        } else if (d->pkt->stream_index != d->video_idx) {
            av_packet_unref(d->pkt);
            continue;
        } else {
            int sret = avcodec_send_packet(d->dec, d->pkt);
            av_packet_unref(d->pkt);
            if (sret < 0 && sret != AVERROR(EAGAIN)) {
                char eb[128];
                fprintf(stderr, "avcodec_send_packet failed: %s\n", av_err(sret, eb, sizeof(eb)));
                return -1;
            }
        }

        for (;;) {
            int rret = avcodec_receive_frame(d->dec, d->frame);
            if (rret == AVERROR(EAGAIN))
                break;
            if (rret == AVERROR_EOF) {
                d->stop = 1;
                break;
            }
            if (rret < 0) {
                char eb[128];
                fprintf(stderr, "avcodec_receive_frame failed: %s\n", av_err(rret, eb, sizeof(eb)));
                return -1;
            }
            st->frames_decoded++;
            if (display_frame(d, p, d->frame, st, sw, sh) != 0) {
                av_frame_unref(d->frame);
                return -1;
            }
            av_frame_unref(d->frame);
            if (d->stop)
                break;
            if (p->max_frames > 0 && st->frames_displayed >= p->max_frames) {
                d->stop = 1;
                break;
            }
        }
        if (d->stop || eof)
            break;
    }
    if (drm_wait_pending(p) != 0)
        return -1;
    return 0;
}

static void usage(const char *argv0)
{
    fprintf(stderr,
            "Usage: %s [options] [video-file]\n"
            "  No file: auto-find first video under /mnt/sdcard/video or /mnt/sdcard\n"
            "  --loop              loop playback until Back button / --touch-exit / signal\n"
            "  --touch-exit        legacy: any tap exits immediately (no OSD controls)\n"
            "  --no-sync           decode and display as fast as possible (benchmark)\n"
            "  --threads N         FFmpeg decoder thread count (default 2)\n"
            "  --frames N          stop after N displayed frames\n"
            "  --dump FILE.ppm     dump the first displayed frame (clean video) to PPM\n"
            "  --dump-osd FILE     dump the first frame with OSD controls to PPM\n"
            "  --dump-paused FILE  dump the paused OSD frame to PPM\n"
            "  --list              list supported video files on TF card and exit\n",
            argv0);
}

int main(int argc, char **argv)
{
    setvbuf(stdout, NULL, _IOLBF, 0);
    player_t p;
    memset(&p, 0, sizeof(p));
    p.drm_fd = -1;
    p.evfd = -1;
    p.sync_playback = 1;
    p.threads = 2;
    p.max_frames = 0;
    const char *path = NULL;
    int list_only = 0;

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--loop") == 0) {
            p.loop = 1;
        } else if (strcmp(argv[i], "--touch-exit") == 0) {
            p.touch_exit = 1;
        } else if (strcmp(argv[i], "--no-sync") == 0) {
            p.sync_playback = 0;
        } else if (strcmp(argv[i], "--threads") == 0 && i + 1 < argc) {
            p.threads = atoi(argv[++i]);
        } else if (strcmp(argv[i], "--frames") == 0 && i + 1 < argc) {
            p.max_frames = atoi(argv[++i]);
        } else if (strcmp(argv[i], "--dump") == 0 && i + 1 < argc) {
            p.dump_path = argv[++i];
        } else if (strcmp(argv[i], "--dump-osd") == 0 && i + 1 < argc) {
            p.dump_osd_path = argv[++i];
        } else if (strcmp(argv[i], "--dump-paused") == 0 && i + 1 < argc) {
            p.dump_paused_path = argv[++i];
        } else if (strcmp(argv[i], "--list") == 0) {
            list_only = 1;
        } else if (strcmp(argv[i], "--help") == 0 || strcmp(argv[i], "-h") == 0) {
            usage(argv[0]);
            return 0;
        } else if (argv[i][0] == '-') {
            fprintf(stderr, "unknown option: %s\n", argv[i]);
            usage(argv[0]);
            return 2;
        } else {
            path = argv[i];
        }
    }

    if (list_only) {
        char found[512];
        if (discover_video(found, sizeof(found)) == 0)
            printf("%s\n", found);
        else
            printf("no video found under /mnt/sdcard/video or /mnt/sdcard\n");
        return 0;
    }

    p.evfd = open(INPUT_DEV, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (p.evfd < 0)
        fprintf(stderr, "warning: open %s failed: %s (touch controls disabled)\n",
                INPUT_DEV, strerror(errno));

    AVFormatContext *fmt = NULL;
    AVCodecContext *dec = NULL;
    AVPacket *pkt = NULL;
    AVFrame *frame = NULL;
    decode_ctx_t d;
    memset(&d, 0, sizeof(d));
    play_stats_t st;
    memset(&st, 0, sizeof(st));
    uint8_t *yuv_buf = NULL;
    int yuv_fd = -1;
    size_t yuv_size = 0;
    int rc = 1;
    int sw = 0, sh = 0;
    const char *codec_name = "?";

    if (p.loop)
        p.sync_playback = 1;

    while (1) {
        char auto_path[512];
        if (!path) {
            if (discover_video(auto_path, sizeof(auto_path)) != 0) {
                fprintf(stderr, "no video file given and none found on TF card\n");
                goto cleanup;
            }
            path = auto_path;
        }

        int ret = avformat_open_input(&fmt, path, NULL, NULL);
        if (ret < 0) {
            char eb[128];
            fprintf(stderr, "avformat_open_input(%s) failed: %s\n", path, av_err(ret, eb, sizeof(eb)));
            goto cleanup;
        }
        ret = avformat_find_stream_info(fmt, NULL);
        if (ret < 0) {
            char eb[128];
            fprintf(stderr, "avformat_find_stream_info failed: %s\n", av_err(ret, eb, sizeof(eb)));
            goto cleanup;
        }
        const AVCodec *codec = NULL;
        int vidx = av_find_best_stream(fmt, AVMEDIA_TYPE_VIDEO, -1, -1, &codec, 0);
        if (vidx < 0 || !codec) {
            fprintf(stderr, "no supported video stream in %s\n", path);
            goto cleanup;
        }
        dec = avcodec_alloc_context3(codec);
        if (!dec) {
            fprintf(stderr, "avcodec_alloc_context3 failed\n");
            goto cleanup;
        }
        ret = avcodec_parameters_to_context(dec, fmt->streams[vidx]->codecpar);
        if (ret < 0) {
            fprintf(stderr, "avcodec_parameters_to_context failed\n");
            goto cleanup;
        }
        dec->thread_count = p.threads;
        ret = avcodec_open2(dec, codec, NULL);
        if (ret < 0) {
            char eb[128];
            fprintf(stderr, "avcodec_open2 failed: %s\n", av_err(ret, eb, sizeof(eb)));
            goto cleanup;
        }
        codec_name = codec->name ? codec->name : "?";
        d.fmt = fmt;
        d.dec = dec;
        d.video_idx = vidx;
        AVStream *vst = fmt->streams[vidx];
        d.tb = av_q2d(vst->time_base);
        AVRational fr = vst->avg_frame_rate;
        if (fr.num <= 0 || fr.den <= 0)
            fr = vst->r_frame_rate;
        d.fps = (fr.num > 0 && fr.den > 0) ? av_q2d(fr) : 30.0;
        if (d.fps < 1.0 || d.fps > 240.0)
            d.fps = 30.0;
        sw = dec->width;
        sh = dec->height;
        if (sw <= 0 || sh <= 0 || (sw & 1) || (sh & 1)) {
            fprintf(stderr, "unsupported video dimensions %dx%d (need even width/height)\n", sw, sh);
            goto cleanup;
        }
        if ((int64_t)sw * sh > 1280LL * 720LL) {
            fprintf(stderr, "unsupported resolution %dx%d: this RK3506 build supports up to 720P (1280x720)\n", sw, sh);
            goto cleanup;
        }
        pkt = av_packet_alloc();
        frame = av_frame_alloc();
        if (!pkt || !frame) {
            fprintf(stderr, "alloc packet/frame failed\n");
            goto cleanup;
        }
        yuv_size = (size_t)sw * (size_t)sh * 3 / 2;
        if (alloc_cma_buffer(yuv_size, &yuv_fd, (void **)&yuv_buf) != 0)
            goto cleanup;
        if (drm_setup(&p) != 0)
            goto cleanup;
        if (rga_init(&d.rga, &p, sw, sh, yuv_fd) != 0)
            goto cleanup;
        d.yuv_buf = yuv_buf;
        d.pkt = pkt;
        d.frame = frame;
        d.sync_playback = p.sync_playback;
        d.next_buf = 1; // buf0 is current front; draw the first frame into buf1
        double duration = 0.0;
        if (fmt->duration != AV_NOPTS_VALUE)
            duration = (double)fmt->duration / (double)AV_TIME_BASE;
        if (duration <= 0.0 && vst->duration != AV_NOPTS_VALUE)
            duration = (double)vst->duration * d.tb;
        p.duration = duration;
        p.paused = 0;
        p.pause_started = 0.0;
        p.paused_total = 0.0;
        p.exit_requested = 0;
        p.home_requested = 0;
        p.osd_visible_until = now_sec() + 3.0;
        p.dumped_osd = 0;
        p.paused_dumped = 0;
        p.touch_down_state = 0;

        printf("PLAYER_START: file=%s codec=%s %dx%d pix_fmt=%s fps=%.2f threads=%d sync=%d\n",
               path, codec_name, sw, sh, av_get_pix_fmt_name(dec->pix_fmt), d.fps,
               p.threads, p.sync_playback);

        memset(&st, 0, sizeof(st));
        double t_start = now_sec();
        if (decode_loop(&d, &p, &st, sw, sh) != 0) {
            fprintf(stderr, "playback failed\n");
            goto cleanup;
        }
        double elapsed = now_sec() - t_start;
        print_stats(&d, &p, &st, elapsed, codec_name, sw, sh);

        if (!p.loop || p.exit_requested)
            break;
        // Rewind for loop mode.
        rga_deinit(&d.rga);
        av_frame_free(&frame);
        av_packet_free(&pkt);
        avcodec_free_context(&dec);
        avformat_close_input(&fmt);
        if (yuv_buf && yuv_buf != MAP_FAILED)
            munmap(yuv_buf, yuv_size);
        if (yuv_fd >= 0)
            close(yuv_fd);
        yuv_buf = NULL;
        yuv_fd = -1;
        fmt = NULL;
        dec = NULL;
        pkt = NULL;
        frame = NULL;
        yuv_buf = NULL;
        memset(&d, 0, sizeof(d));
        memset(&st, 0, sizeof(st));
    }
    rc = 0;

cleanup:
    rga_deinit(&d.rga);
    if (frame)
        av_frame_free(&frame);
    if (pkt)
        av_packet_free(&pkt);
    if (dec)
        avcodec_free_context(&dec);
    if (fmt)
        avformat_close_input(&fmt);
    if (yuv_buf && yuv_buf != MAP_FAILED)
        munmap(yuv_buf, yuv_size);
    if (yuv_fd >= 0)
        close(yuv_fd);
    drm_teardown(&p);
    if (p.evfd >= 0)
        close(p.evfd);
    if (p.home_requested)
        return 42;
    return rc;
}
