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

The pinned upstream says that no real hardware has been tried. Read in its source, and in one start in QEMU without
any virtio device:

| Needed | Today | Missing |
|---|---|---|
| Start from the board's firmware | a UEFI loader and a disk image that has it (`cargo xtask image`) | UEFI firmware for the board that passes a device tree: from others, not tried |
| First messages | PL011 serial port from the device tree | before the final memory map only an address below 1 GB is used, else `0x09000000`: on a board with its port higher, and memory there, that is a write to memory. If the firmware names no PL011 port, the kernel goes on writing there for good. **First thing to correct**: no console is better than that address |
| Interrupts, timer | GICv2 and v3, ARM generic timer | nothing known |
| Screen | the firmware's framebuffer, 32 bits a pixel, blue first in memory | firmware that offers another order is refused |
| Disk | virtio only. Without a disk the kernel gives a shell on the serial port, and the document service refuses to start | **a driver** for the SD card or USB storage |
| Keyboard, mouse | virtio only | **a driver** for the USB controller, and USB HID |
| Random numbers | virtio only. Without them the system gives none, on purpose, so no key and no account can be made | **a driver** for the board's generator |
| Clock | PL031 | another clock, or the time set by hand |

Three drivers and one correction, all in the kernel below MBOS, where upstream is reused and not duplicated. They are worth writing only
after stage 1, and first offered upstream. Order: messages, random numbers, disk, input.

What can be tried first, without any of them: copy the image of `cargo xtask image --release` on a card with UEFI
firmware, a serial cable on, and see whether the shell's prompt `vibe:/$` comes. Either answer is worth an issue.
