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
/* Touch exit (optional)                                               */
/* ------------------------------------------------------------------ */

static int touch_pressed(int evfd)
{
    if (evfd < 0)
        return 0;
    struct input_event evs[32];
    int hit = 0;
    for (;;) {
        ssize_t r = read(evfd, evs, sizeof(evs));
        if (r <= 0)
            break;
        int count = (int)(r / (ssize_t)sizeof(struct input_event));
        for (int i = 0; i < count; i++) {
            if (evs[i].type == EV_KEY && evs[i].code == BTN_TOUCH && evs[i].value == 1)
                hit = 1;
            if (evs[i].type == EV_ABS && evs[i].code == ABS_MT_TRACKING_ID && evs[i].value >= 0)
                hit = 1;
        }
    }
    return hit;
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

static void print_stats(const decode_ctx_t *d, const play_stats_t *st,
                        double elapsed, const char *codec_name, int sw, int sh)
{
    double fps = elapsed > 0.0 ? (double)st->frames_displayed / elapsed : 0.0;
    long long denom = st->frames_displayed > 0 ? st->frames_displayed : 1;
    printf("PLAYER_SUMMARY: file=%s codec=%s %dx%d target_fps=%.2f "
           "decoded=%lld displayed=%lld dropped=%lld elapsed_ms=%.1f avg_fps=%.2f "
           "rga_avg_ms=%.2f rga_max_ms=%.2f flip_avg_ms=%.2f flip_max_ms=%.2f\n",
           d->fmt->url ? d->fmt->url : "-", codec_name, sw, sh, d->fps,
           st->frames_decoded, st->frames_displayed, st->frames_dropped,
           elapsed * 1000.0, fps,
           st->rga_total_s * 1000.0 / (double)denom,
           st->rga_max_s * 1000.0,
           st->flip_total_s * 1000.0 / (double)denom,
           st->flip_max_s * 1000.0);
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

    if (d->sync_playback) {
        double due = d->wall_start + (t - d->pts_base);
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

    if (drm_present_async(p, d->next_buf) != 0)
        return -1;
    d->next_buf ^= 1;
    st->frames_displayed++;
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
            if (p->touch_exit && touch_pressed(p->evfd)) {
                d->stop = 1;
                break;
            }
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
            "  --loop              loop playback until --touch-exit / signal\n"
            "  --touch-exit        exit when the touchscreen is tapped\n"
            "  --no-sync           decode and display as fast as possible (benchmark)\n"
            "  --threads N         FFmpeg decoder thread count (default 2)\n"
            "  --frames N          stop after N displayed frames\n"
            "  --dump FILE.ppm     dump the first displayed frame to PPM\n"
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

    if (p.touch_exit) {
        p.evfd = open(INPUT_DEV, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (p.evfd < 0)
            fprintf(stderr, "warning: open %s failed: %s\n", INPUT_DEV, strerror(errno));
    }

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
        print_stats(&d, &st, elapsed, codec_name, sw, sh);

        if (!p.loop || (p.touch_exit && p.evfd >= 0 && touch_pressed(p.evfd)))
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
    return rc;
}
