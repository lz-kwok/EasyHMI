// EasyHMI Stage-0 hardware probe for RK3506:
//   - DRM/KMS: connector detection, dumb buffer allocation, modeset, page flip
//   - evdev: Goodix touchscreen ABS ranges and touch events
//
// Build (cross):
//   source scripts/env-rk3506.sh
//   arm-buildroot-linux-gnueabihf-gcc -O2 -Wall -Wextra tests/hardware/drm_evdev_probe.c $(pkg-config --cflags --libs libdrm) -o /tmp/drm_evdev_probe
//
// Run on board:
//   drm_evdev_probe [seconds] [--touch-only]

#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <xf86drm.h>
#include <xf86drmMode.h>

#define DRM_CARD "/dev/dri/card0"
#define INPUT_DEV "/dev/input/event0"

typedef struct {
    uint32_t handle;
    uint32_t fb_id;
    uint32_t pitch;
    uint64_t size;
    void *map;
} dumb_buf_t;

static uint64_t now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000ULL + (uint64_t)ts.tv_nsec / 1000000ULL;
}

static void fill_pattern(uint32_t *px, int w, int h, int frame,
                         int touch_x, int touch_y, int touching)
{
    static const uint32_t bars[8] = {
        0x00FFFFFF, 0x0000FFFF, 0x00FFFF00, 0x0000FF00,
        0x00FF00FF, 0x000000FF, 0x00FF0000, 0x00000000
    };
    for (int y = 0; y < h; y++) {
        for (int x = 0; x < w; x++) {
            int b = (x * 8) / w;
            if (b < 0) b = 0;
            if (b > 7) b = 7;
            px[y * w + x] = bars[b];
        }
    }

    /* Orientation markers: TL=red, TR=green, BL=blue, BR=white */
    int sq = (w < h ? w : h) / 8;
    for (int y = 0; y < sq; y++) {
        for (int x = 0; x < sq; x++) {
            px[y * w + x] = 0x000000FF;                         /* TL red (BGRA) */
            px[y * w + (w - 1 - x)] = 0x0000FF00;               /* TR green */
            px[(h - 1 - y) * w + x] = 0x00FF0000;               /* BL blue */
            px[(h - 1 - y) * w + (w - 1 - x)] = 0x00FFFFFF;     /* BR white */
        }
    }

    /* Animated white marker bar along the bottom, proves page flip updates */
    int bar_w = w / 10;
    int bar_x = (frame * 8) % (w - bar_w);
    int y0 = h - h / 10;
    for (int y = y0; y < h; y++) {
        for (int x = bar_x; x < bar_x + bar_w; x++) {
            px[y * w + x] = 0x00FFFFFF;
        }
    }

    /* Touch crosshair */
    if (touching) {
        if (touch_x < 0) touch_x = 0;
        if (touch_x >= w) touch_x = w - 1;
        if (touch_y < 0) touch_y = 0;
        if (touch_y >= h) touch_y = h - 1;
        for (int d = -3; d <= 3; d++) {
            int x = touch_x + d;
            int y = touch_y + d;
            if (x >= 0 && x < w) px[touch_y * w + x] = 0x0000FFFF; /* yellow H */
            if (y >= 0 && y < h) px[y * w + touch_x] = 0x0000FFFF; /* yellow V */
        }
        for (int y = touch_y - 12; y <= touch_y + 12; y++) {
            if (y < 0 || y >= h) continue;
            int x1 = touch_x - 12, x2 = touch_x + 12;
            if (x1 >= 0) px[y * w + x1] = 0x00FFFFFF;
            if (x2 < w) px[y * w + x2] = 0x00FFFFFF;
        }
        for (int x = touch_x - 12; x <= touch_x + 12; x++) {
            if (x < 0 || x >= w) continue;
            int y1 = touch_y - 12, y2 = touch_y + 12;
            if (y1 >= 0) px[y1 * w + x] = 0x00FFFFFF;
            if (y2 < h) px[y2 * w + x] = 0x00FFFFFF;
        }
    }
}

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
    printf("DRM dumb buffer: handle=%u fb=%u pitch=%u size=%llu\n",
           b->handle, b->fb_id, b->pitch, (unsigned long long)b->size);
    return 0;
}

static void destroy_dumb(int fd, dumb_buf_t *b)
{
    if (b->map && b->map != MAP_FAILED) munmap(b->map, b->size);
    if (b->fb_id) drmModeRmFB(fd, b->fb_id);
    if (b->handle) {
        struct drm_mode_destroy_dumb req;
        memset(&req, 0, sizeof(req));
        req.handle = b->handle;
        drmIoctl(fd, DRM_IOCTL_MODE_DESTROY_DUMB, &req);
    }
    memset(b, 0, sizeof(*b));
}

static void print_connector_info(drmModeConnector *c, drmModeModeInfo *m)
{
    printf("DRM connector: id=%u type=%d status=%s modes=%d\n",
           c->connector_id, c->connector_type,
           c->connection == DRM_MODE_CONNECTED ? "connected" : "disconnected",
           c->count_modes);
    if (m) {
        printf("DRM mode: %ux%u@%uHz name=\"%s\" clock=%u\n",
               m->hdisplay, m->vdisplay, m->vrefresh, m->name, m->clock);
    }
}

static int process_drm_events(int fd, uint64_t *last_flip_ms)
{
    char buf[1024];
    int flips = 0;
    ssize_t n = read(fd, buf, sizeof(buf));
    if (n <= 0) return 0;
    ssize_t off = 0;
    while (off + (ssize_t)sizeof(struct drm_event) <= n) {
        struct drm_event *e = (struct drm_event *)(buf + off);
        if (e->type == DRM_EVENT_FLIP_COMPLETE) {
            flips++;
            *last_flip_ms = now_ms();
        }
        off += (ssize_t)e->length;
    }
    return flips;
}

int main(int argc, char **argv)
{
    int duration_s = 15;
    if (argc > 1) {
        int v = atoi(argv[1]);
        if (v > 0) duration_s = v;
    }
    printf("EasyHMI RK3506 hardware probe, duration=%ds\n", duration_s);
    fflush(stdout);

    /* ---------------- evdev setup ---------------- */
    int evfd = open(INPUT_DEV, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
    if (evfd < 0) {
        perror("open " INPUT_DEV);
        return 1;
    }
    char name[128] = {0};
    if (ioctl(evfd, EVIOCGNAME(sizeof(name) - 1), name) < 0) strcpy(name, "unknown");
    struct input_absinfo ax, ay;
    memset(&ax, 0, sizeof(ax));
    memset(&ay, 0, sizeof(ay));
    ioctl(evfd, EVIOCGABS(ABS_X), &ax);
    ioctl(evfd, EVIOCGABS(ABS_Y), &ay);
    printf("EVDEV: %s, ABS_X %d..%d, ABS_Y %d..%d\n",
           name, ax.minimum, ax.maximum, ay.minimum, ay.maximum);

    /* ---------------- DRM setup ---------------- */
    int drm_fd = open(DRM_CARD, O_RDWR | O_CLOEXEC);
    if (drm_fd < 0) {
        perror("open " DRM_CARD);
        close(evfd);
        return 1;
    }
    drmModeRes *res = drmModeGetResources(drm_fd);
    if (!res) {
        perror("drmModeGetResources");
        close(drm_fd);
        close(evfd);
        return 1;
    }
    drmModeConnector *conn = NULL;
    drmModeModeInfo mode;
    memset(&mode, 0, sizeof(mode));
    for (int i = 0; i < res->count_connectors; i++) {
        drmModeConnector *c = drmModeGetConnector(drm_fd, res->connectors[i]);
        if (!c) continue;
        if (c->connection == DRM_MODE_CONNECTED && c->count_modes > 0) {
            conn = c;
            mode = c->modes[0];
            break;
        }
        drmModeFreeConnector(c);
    }
    if (!conn) {
        fprintf(stderr, "No connected DRM connector with modes\n");
        drmModeFreeResources(res);
        close(drm_fd);
        close(evfd);
        return 1;
    }
    print_connector_info(conn, &mode);

    uint32_t crtc_id = 0;
    if (conn->encoder_id) {
        drmModeEncoder *enc = drmModeGetEncoder(drm_fd, conn->encoder_id);
        if (enc) {
            crtc_id = enc->crtc_id ? enc->crtc_id : enc->possible_crtcs ? 0 : 0;
            if (!crtc_id && res->count_crtcs > 0) {
                for (int i = 0; i < 32; i++) {
                    if (enc->possible_crtcs & (1u << i)) {
                        if (i < res->count_crtcs) crtc_id = res->crtcs[i];
                        break;
                    }
                }
            }
            drmModeFreeEncoder(enc);
        }
    }
    if (!crtc_id && res->count_crtcs > 0) crtc_id = res->crtcs[0];
    printf("DRM crtc: id=%u\n", crtc_id);

    drmModeCrtc *old_crtc = drmModeGetCrtc(drm_fd, crtc_id);
    int w = (int)mode.hdisplay;
    int h = (int)mode.vdisplay;

    dumb_buf_t bufs[2];
    memset(bufs, 0, sizeof(bufs));
    if (create_dumb(drm_fd, w, h, &bufs[0]) != 0 ||
        create_dumb(drm_fd, w, h, &bufs[1]) != 0) {
        destroy_dumb(drm_fd, &bufs[0]);
        destroy_dumb(drm_fd, &bufs[1]);
        drmModeFreeConnector(conn);
        drmModeFreeResources(res);
        close(drm_fd);
        close(evfd);
        return 1;
    }

    fill_pattern((uint32_t *)bufs[0].map, w, h, 0, 0, 0, 0);
    if (drmModeSetCrtc(drm_fd, crtc_id, bufs[0].fb_id, 0, 0,
                       &conn->connector_id, 1, &mode) != 0) {
        fprintf(stderr, "drmModeSetCrtc failed: %s\n", strerror(errno));
        destroy_dumb(drm_fd, &bufs[0]);
        destroy_dumb(drm_fd, &bufs[1]);
        if (old_crtc) drmModeFreeCrtc(old_crtc);
        drmModeFreeConnector(conn);
        drmModeFreeResources(res);
        close(drm_fd);
        close(evfd);
        return 1;
    }
    printf("DRM modeset OK: %dx%d, dumb buffer + modeset active\n", w, h);
    fflush(stdout);
    usleep(120 * 1000);

    /* ---------------- event loop ---------------- */
    int next = 1;
    int frame = 0, flips = 0, touch_downs = 0, touch_reports = 0;
    int raw_x = -1, raw_y = -1, tx = 0, ty = 0;
    int down = 0, was_down = 0;
    uint64_t start = now_ms();
    uint64_t last_flip = start;
    uint64_t duration_ms = (uint64_t)duration_s * 1000ULL;

    while (now_ms() - start < duration_ms) {
        /* consume evdev events */
        struct input_event evs[64];
        ssize_t r;
        while ((r = read(evfd, evs, sizeof(evs))) > 0) {
            int count = (int)(r / (ssize_t)sizeof(struct input_event));
            for (int i = 0; i < count; i++) {
                struct input_event *e = &evs[i];
                if (e->type == EV_ABS) {
                    if (e->code == ABS_X || e->code == ABS_MT_POSITION_X)
                        raw_x = e->value;
                    else if (e->code == ABS_Y || e->code == ABS_MT_POSITION_Y)
                        raw_y = e->value;
                    else if (e->code == ABS_MT_TRACKING_ID && e->value >= 0)
                        down = 1;
                } else if (e->type == EV_KEY && e->code == BTN_TOUCH) {
                    down = e->value;
                } else if (e->type == EV_SYN && e->code == SYN_REPORT) {
                    if (raw_x >= 0 && raw_y >= 0) {
                        int xmax = ax.maximum > ax.minimum ? ax.maximum : (w - 1);
                        int ymax = ay.maximum > ay.minimum ? ay.maximum : (h - 1);
                        tx = (raw_x - ax.minimum) * (w - 1) / (xmax > 0 ? xmax : 1);
                        ty = (raw_y - ay.minimum) * (h - 1) / (ymax > 0 ? ymax : 1);
                        if (tx < 0) tx = 0;
                        if (tx >= w) tx = w - 1;
                        if (ty < 0) ty = 0;
                        if (ty >= h) ty = h - 1;
                    }
                    if (down) {
                        if (!was_down) {
                            touch_downs++;
                            printf("TOUCH down raw=(%d,%d) screen=(%d,%d)\n",
                                   raw_x, raw_y, tx, ty);
                        } else {
                            printf("TOUCH move raw=(%d,%d) screen=(%d,%d)\n",
                                   raw_x, raw_y, tx, ty);
                        }
                        touch_reports++;
                        fflush(stdout);
                    } else if (was_down) {
                        printf("TOUCH up raw=(%d,%d)\n", raw_x, raw_y);
                        fflush(stdout);
                    }
                    was_down = down;
                }
            }
        }

        /* draw next free buffer */
        fill_pattern((uint32_t *)bufs[next].map, w, h, frame,
                     tx, ty, down);
        if (drmModePageFlip(drm_fd, crtc_id, bufs[next].fb_id,
                            DRM_MODE_PAGE_FLIP_EVENT, NULL) != 0) {
            fprintf(stderr, "drmModePageFlip failed: %s\n", strerror(errno));
            break;
        }

        /* wait for page-flip completion */
        struct pollfd pfd = { .fd = drm_fd, .events = POLLIN };
        int pr = poll(&pfd, 1, 500);
        if (pr <= 0) {
            fprintf(stderr, "page flip timeout (poll=%d)\n", pr);
            break;
        }
        int got = process_drm_events(drm_fd, &last_flip);
        if (got <= 0) continue;
        flips += got;
        next ^= 1;
        frame++;
    }

    uint64_t elapsed = now_ms() - start;
    printf("SUMMARY: flip_frames=%d touch_downs=%d touch_reports=%d elapsed=%llums fps=%.1f\n",
           flips, touch_downs, touch_reports,
           (unsigned long long)elapsed,
           elapsed > 0 ? (double)flips * 1000.0 / (double)elapsed : 0.0);

    /* restore original CRTC, or disable if restore is not possible */
    int restored = 0;
    if (old_crtc && old_crtc->buffer_id && old_crtc->mode_valid) {
        uint32_t old_conn = conn->connector_id;
        if (drmModeSetCrtc(drm_fd, old_crtc->crtc_id, old_crtc->buffer_id,
                           old_crtc->x, old_crtc->y, &old_conn, 1,
                           &old_crtc->mode) == 0) {
            restored = 1;
        }
    }
    if (!restored) {
        drmModeSetCrtc(drm_fd, crtc_id, 0, 0, 0, NULL, 0, NULL);
    }
    printf("DRM restore: %s\n", restored ? "original CRTC restored" : "CRTC disabled");

    if (old_crtc) drmModeFreeCrtc(old_crtc);
    destroy_dumb(drm_fd, &bufs[0]);
    destroy_dumb(drm_fd, &bufs[1]);
    drmModeFreeConnector(conn);
    drmModeFreeResources(res);
    close(drm_fd);
    close(evfd);
    return flips > 0 ? 0 : 1;
}
