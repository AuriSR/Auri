<a id="ResourceMonitor"></a>

# Resource Monitor

The Resource Monitor tells you what your computer is busy with and what it has left: the processor, the memory, the disks, the graphics card, the wireless network and more.
It works like the Resource Monitor add-on for NVDA.

<a id="ResourceMonitorKeys"></a>

## Its Keys

Press Auri+Shift+E. You hear a short beep, and from then on each of these keys gives a report:

| Key | Report |
|---|---|
| Space | A summary: the memory in use, the load of the processor and the load average. |
| C | The processor: its load, its temperature if a sensor tells it, the load averages of the last one, five and fifteen minutes, and the load of each core. |
| M | The memory and the swap space. |
| D | The disks: how full each filesystem is that holds your files, also on removable media and on the network. |
| W | The wireless network: its name, the strength of the signal and how it is secured. |
| O | The operating system: the distribution, the architecture, the kernel, the desktop and the display server. |
| U | How long the computer has been running. |
| G | The graphics cards: how busy and how warm they are. |
| Shift+G | The memory of the graphics cards. |

Press the key of a report twice quickly to copy the report to the clipboard.

The keys stay on, so you can ask for one report after another.
Escape turns them off, with a lower and longer beep.
Any other key turns them off too, without a sound, and then does what it always does.
If the beeps cannot be heard, Auri says "Resource Monitor" and "Resource Monitor closed" instead.

If you would rather give each report a key of its own, do that in the [Input Gestures](getting-started.md#InputGestures) window, in the category Resource Monitor.
Such a key works at any time, without Auri+Shift+E.

<a id="ResourceMonitorOnce"></a>

## One Report at a Time

If you mostly want a single report, set [Lock Resource Monitor layer when the layer command is pressed](settings.md#resource_monitor.lock_layer) to "Repeatedly".
Auri+Shift+E pressed once then waits for one report and turns the keys off after it.
Pressed again before you ask for a report, it keeps them on until Escape; the second beep is higher.

<a id="ResourceMonitorReports"></a>

## What the Reports Mean

* The load of the processor is measured over about a third of a second, so the report comes a moment after the key.
* The load average is the number of programs that wanted the processor at the same time. On a computer with eight cores, 8.00 means that all of them were busy.
* Memory that the system uses only to speed up the disks counts as free, because programs get it when they need it.
* A filesystem that is mounted in several folders is reported once. A network folder whose server does not answer within a second is said to be not available.
* Graphics cards from AMD tell everything. Those from NVIDIA do with NVIDIA's own driver and its program `nvidia-smi`. Most of those from Intel tell neither how busy nor how warm they are.
* The wireless network is asked of NetworkManager or iwd. Without either of them, Auri says only what the kernel knows, and the name of the network only if the program `iw` is installed.

You can choose the [unit of temperatures](settings.md#resource_monitor.temperature_unit) and [how sizes are written](settings.md#resource_monitor.size_notation).

<a id="WifiNotices"></a>

## When the Wireless Network Changes

Auri tells you by itself when the computer is connected to a wireless network or disconnected from it, with a sound and a message such as "Connected to Home".
It also tells you when wireless devices are enabled or disabled.
This needs NetworkManager or iwd.

With [Wi-Fi connect/disconnect status notification](settings.md#resource_monitor.wifi_notices) you choose only the message, only the sound, both or neither.
