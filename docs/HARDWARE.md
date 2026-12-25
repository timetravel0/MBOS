# Real ARM64 hardware: the gate, and what is missing

MBOS has run in QEMU only. No board was reachable from where this was written, so nothing here is a result on
hardware; what was tried is said, and the rest is steps for a person with a board.

**The gate.** "Works on real hardware" may be said when the steps of the [quickstart](QUICKSTART.md) work on
one named ARM64 board, of the Raspberry Pi 4 or 5 class, **without QEMU**, with the console log and photographs of
the screen kept, and the documents still there after the power was cut.

## Stage 1: the board's processor runs MBOS, inside QEMU

Half an hour, no change to the code. It shows that MBOS works on a real ARM64 processor instead of an
emulated one; it does not pass the gate. On the board, with a 64-bit Raspberry Pi OS or Ubuntu and a desktop:

```sh
sudo apt install git curl python3 qemu-system-arm qemu-system-gui
git clone --depth 1 https://github.com/timetravel0/MBOS.git && cd MBOS
bash quickstart.sh --verify
python3 arm64/walkthrough.py --approval
sudo usermod -aG kvm "$USER"
```

QEMU 8 or later is needed: `--verify` says so if the distribution has an older one, and then a newer distribution is the
short way. The walkthrough emulates, and says how long it takes. Then log out and in, for the last line, and:

```sh
MBOS_KVM=1 python3 arm64/walkthrough.py --approval
```

Expected: `WALKTHROUGH PASS` both times, the second faster. Please send
`arm64/.quickstart/walkthrough/times.json` and `console.log` of both, and the model of the board, in
[an issue](https://github.com/timetravel0/MBOS/issues).

**Tried here, emulated** (2026-12-25, QEMU 8.2.2, published release): the desktop comes up also with the older interrupt
controller, GICv2, which is the kind these boards have, and when the kernel is entered at EL2, as firmware does
(`-machine virt,gic-version=2,virtualization=on`). `MBOS_KVM` itself was never run.

## Stage 2: without QEMU

The pinned upstream says that no real hardware has been tried. Read in its source, and in starts in QEMU without
any virtio device:

| Needed | Today | Missing |
|---|---|---|
| Start from the board's firmware | a UEFI loader and a disk image that has it (`cargo xtask image`) | UEFI firmware for the board that passes a device tree: from others, not tried |
| Addresses from the device tree | taken as written in each node | on these boards the devices sit behind a bus and their addresses have to be **translated** (`ranges`); upstream does not, and says so. Without it the serial port, the interrupt controller and all the rest are looked for in the wrong place. **First thing to correct** |
| First messages | PL011 serial port, if the device tree names one | the Raspberry Pi 4 tree names another kind of port, and then the kernel writes to `0x09000000` for good, which there is memory; before the final memory map it does so also for a port above 1 GB. No console is better than that address |
| Interrupts, timer | GICv2 and v3, ARM generic timer | nothing known |
| Screen | the firmware's framebuffer, 32 bits a pixel, blue first in memory | firmware that offers another order is refused |
| Disk | virtio only. Without a disk the kernel gives a shell on the serial port, and the document service refuses to start | **a driver** for the SD card or USB storage |
| Keyboard, mouse | virtio only | **a driver** for the USB controller, and USB HID |
| Random numbers | virtio only. Without them the system gives none, on purpose, so no key and no account can be made | **a driver** for the board's generator |
| Clock | PL031 | another clock, or the time set by hand |

Three drivers and two corrections, all in the kernel below MBOS, where upstream is reused and not duplicated. They are worth writing only
after stage 1, and first offered upstream. Order: addresses, messages, random numbers, disk, input.

**Tried on an emulated Raspberry Pi 4** (2026-12-25; QEMU 10.0.2 from Debian, `-M raspi4b`; the kernel and programs of the
published release, unchanged; the device tree of Debian's Linux 6.1). An emulated board is not a board: this passes no
gate.

| Device tree | What happened |
|---|---|
| as it is | nothing on either serial port. The processor was found in the kernel's idle loop: it had started, and could not say so |
| serial port PL011 chosen, nothing else | nothing; stopped waiting for a port at an address not translated |
| the same, with the addresses of the serial port and of the interrupt controller already translated | **the shell of MBOS on the serial port**; commands typed there answered; a pause of 2 s took about 2 s. One processor of four. No screen, disk, clock or random numbers, so the document service refused to start, as it should |

To repeat it, with `bcm2711-rpi-4-b.dtb` from a Linux for the board, QEMU 9 or later, and the files that
`quickstart.sh` leaves in `arm64/.quickstart`:

```sh
dtc -I dtb -O dts bcm2711-rpi-4-b.dtb | sed \
  -e 's/stdout-path = .*/stdout-path = "serial0:115200n8";/' \
  -e 's/reg = <0x7e201000 0x200>/reg = <0xfe201000 0x200>/' \
  -e 's/<0x40041000 0x1000 0x40042000 0x2000 0x40044000 0x2000 0x40046000 0x2000>/<0xff841000 0x1000 0xff842000 0x2000 0xff844000 0x2000 0xff846000 0x2000>/' |
  dtc -I dts -O dtb -o pi4.dtb
qemu-system-aarch64 -M raspi4b -display none -serial stdio -monitor none -dtb pi4.dtb \
  -kernel arm64/.quickstart/mbos-*-kernel.bin -initrd arm64/.quickstart/mbos-*-example.img
```

**On a real Raspberry Pi 4** the same three files, on a card with the board's own firmware and a serial cable on
the header, are the first thing worth trying: the prompt `vibe:/$` is the answer. Nobody has done it. The firmware changes
the device tree it hands over and may give the PL011 port to Bluetooth, so it can fail for reasons not seen here; either
result is worth an issue.
