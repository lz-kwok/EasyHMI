#!/bin/sh
### BEGIN INIT INFO
# Provides:       usbdevice
# Required-Start: $local_fs $syslog
# Required-Stop:  $local_fs
# Default-Start:  S
# Default-Stop:   K
# Description:    Manage USB device functions
### END INIT INFO

case "$1" in
	start|stop|restart)
		echo "starting usbdevice service, log saved to /var/log/usbdevice.log"
		# dwc2 is a module in the fast-boot kernel; load it only after the
		# desktop first frame so USB host enumeration does not delay display.
		modprobe dwc2 >/tmp/usb-dwc2.log 2>&1 || true
		/sbin/start-stop-daemon -Sbx /usr/bin/usbdevice $1
		;;
	*)
		echo "Usage: [start|stop|restart]" >&2
		exit 3
		;;
esac

:
