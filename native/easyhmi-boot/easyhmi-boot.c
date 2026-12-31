#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#define FIFO_PATH "/tmp/easyhmi-launcher.ready"
#define LOG_PATH  "/tmp/easyhmi-launcher.log"
#define BIN_PATH  "/usr/bin/easyhmi-launcher"

int main(void) {
    unlink(FIFO_PATH);
    unlink(LOG_PATH);
    if (mkfifo(FIFO_PATH, 0666) != 0 && errno != EEXIST) {
        return 0;
    }
    /* O_RDWR keeps both ends open without blocking, so the child's nonblocking
       write to the FIFO can never miss the reader. */
    int fifo = open(FIFO_PATH, O_RDWR | O_CLOEXEC);
    if (fifo < 0) return 0;

    pid_t pid = fork();
    if (pid == 0) {
        int logfd = open(LOG_PATH, O_WRONLY | O_CREAT | O_TRUNC, 0666);
        if (logfd >= 0) {
            dup2(logfd, STDOUT_FILENO);
            dup2(logfd, STDERR_FILENO);
            if (logfd > 2) close(logfd);
        }
        setenv("EASYHMI_READY_FIFO", FIFO_PATH, 1);
        char *argv[] = { (char *)BIN_PATH, NULL };
        execv(BIN_PATH, argv);
        _exit(127);
    }
    if (pid < 0) {
        close(fifo);
        unlink(FIFO_PATH);
        return 0;
    }

    struct pollfd pfd = { .fd = fifo, .events = POLLIN };
    if (poll(&pfd, 1, 5000) > 0) {
        char buf[64];
        (void)read(fifo, buf, sizeof(buf));
    }
    close(fifo);
    unlink(FIFO_PATH);
    return 0;
}
