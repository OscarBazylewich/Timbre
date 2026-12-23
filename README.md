# Timbre

Timbre is a Windows app that makes EQs for headphones and IEMs. It also gives each playback device on your
PC its EQ.

- **Make an EQ.** The app compares a measurement of your headphones or IEMs with a target curve (the sound that you
  want). Then it finds the filters that make the measurement the same as the target. It saves the filters in the
  file that is necessary for your EQ app, or it puts them directly on a device.
- **EQ for each device.** Each playback device has its EQ, and the app changes the EQ automatically. When you
  connect the dongle of your IEMs, their EQ is on. When you connect your Bluetooth earbuds, their EQ is on. Your
  speakers can have no EQ. This part operates through [Equalizer APO](https://sourceforge.net/projects/equalizerapo/),
  which applies the EQ to the sound.

It is a Windows desktop app (Rust, with its screens in Svelte), not a website. It also operates without the internet.

![Make an EQ: the graph of a measurement, its target and the EQ, and the result with its error](docs/result.png)

## Functions

- **Best fit:** this method adds filters one at a time. It keeps the minimum number of filters for the same sound as
  the target. The same sound is a difference of 0.25 dB or less at all frequencies, as the ear hears it. The EQ
  stays in the limits of your EQ app (number of filters, Q, gain, frequency range). Not in the list: another
  parametric EQ, or a graphic EQ with 10, 15, 31 or your own bands.
- **Measurements and targets:** you can use your files. You can also search the online measurement databases
  (squig.link websites, AutoEq) and the files on your PC. The app compares more than one measurement of the same
  model. It changes targets for a different measurement rig (711 coupler, B&K 5128).
- **Target adjustments:** tilt, bass, treble, ear gain and other adjustments. The graph shows each change when you make
  it.
- **Manual EQs:** you can start with an empty EQ, an EQ file (Equalizer APO, Room EQ Wizard, Peace), pasted filters
  or the profile of a device. The app reads them as Equalizer APO plays them. You can drag each filter on the EQ graph
  (frequency and gain), and the mouse wheel changes its Q. When a device uses the EQ, the device plays each change
  while you edit.
- **Saved files for 32 EQ apps and devices**, each in the limits of that app: Equalizer APO, Peace, foobar2000, Roon,
  Wavelet, Poweramp, USB Audio Player PRO, Qudelix, FiiO, miniDSP, EasyEffects and other apps.
- **Listen:** you hear the EQ through your headphones, at the same level. A blind test hides the names, and you
  pick the version that sounds best.
- **Graph tracer:** this tool changes an image of a frequency response graph (for example, a data sheet or a
  screenshot from a website) into a measurement or a target. It reads the axes with the text reader of Windows. Some
  databases do not let other programs download their files. For their entries (measurements and targets), the app
  opens the website in your browser. Then it automatically traces an image of the graph that you copy.
- **Devices and the tray:** profiles for each device, a tray icon, a hotkey, notifications, and a test that shows if
  Equalizer APO uses the EQ. The on/off hotkey disables the EQ of the active device and enables it again, to compare.
  Each “off” has the same loudness as the EQ: only the sound is different (a setting makes “off” no EQ, with no
  other change). You can also update a profile with a new EQ.
  The devices that have the profile on use the new EQ, and Undo is available. You can remove a device that is not
  connected from Devices.
- **Help in the app:** the Guide with demos, and Help for each setting and each name in the app. You can also use
  the app with a keyboard and with a screen reader.
- **Light or dark,** as in Windows. With a contrast theme of Windows, the app uses the colors of that theme.

## Screenshots

<p>
  <img src="docs/filters.png" width="49%" alt="The filters of a result: a slider for each filter, below the EQ graph with its handles">
  <img src="docs/devices.png" width="49%" alt="Devices: a USB dongle with two EQ profiles from the app, and one of them is on">
</p>

## Necessary software

- Windows 10 or 11, 64-bit
- [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) for the EQ of each device (Make an EQ operates
  without it)
- Microsoft Edge WebView2 Runtime, which Windows 11 has. If it is missing, the app tells you where to download it.

## Install the app

1. Download `Timbre Setup <version>.exe` from [the newest version on GitHub](https://github.com/OscarBazylewich/Timbre/releases/latest).
2. Start the file.

The installer installs the app for your Windows account only (an administrator password is not necessary). The
installer does not have a digital signature. So, Windows can show "Windows protected your PC". If Windows shows this
message, click **More info**. Then click **Run anyway**.

To update the app, start the Setup file of a newer version. The installer keeps your files and settings.

Before version 2.0, the name of the app was AutoEQ Studio. The installer of Timbre updates it in the same way.

## Make the app from the source code

You must have:

- [Rust](https://rustup.rs) (rustup installs the version that `rust\rust-toolchain.toml` names)
- The C++ build tools of [Visual Studio](https://visualstudio.microsoft.com/downloads/) and [CMake](https://cmake.org/download/)
- [Node.js](https://nodejs.org) 26
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install JRSoftware.InnoSetup --scope user`)

Then, in the folder of the repository:

1. `npm ci --prefix web`
2. `cd rust`
3. `cargo run -p check --release -- installer`

This makes `releases\Timbre Setup <version>.exe`. With `--test-build`, the command makes the installer of
"Timbre (test)", which has its own names and folders. So, it does not change a Timbre that you installed.

[README.txt](README.txt) has the full instructions for all screens and settings.

## Your files

The app keeps your targets, measurements and saved EQs in `Documents\Timbre`. You can select a
different folder in Settings > Your files. The app keeps the settings and History in its `data` folder, or in
AppData if you installed the app. This repository does not contain your data.

## Tests and code

- `rust\` has the app and all its calculations, one folder for each part ([rust\README.md](rust/README.md)). `web\`
  has the screens (Svelte and TypeScript).
- One command does all the checks and tests, from the `rust` folder: `cargo run -p check --release`. With `--quick`, it
  does not do the slow tests. With `--since main`, it does only the parts that your changes can affect.
- The tests use temporary folders, a test Equalizer APO folder and replacements for the devices, the sound, the tray and
  the registry. They do not change your files and settings or Equalizer APO, and they do not connect to the internet.
- GitHub does the same checks on Windows for each push to `main` and each pull request.

## Code and data from other sources

- [AutoEq](https://github.com/jaakkopasanen/AutoEq) by Jaakko Pasanen ([MIT](samples/AutoEq%20LICENSE.txt)): its
  measurements, and the targets in `samples`.
- [squig.link](https://squig.link): the measurement databases.
- [Poppins](https://fonts.google.com/specimen/Poppins), the font of the app (`web/src/theme/fonts`, SIL Open Font
  License).
- [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), which applies the EQ to each device.

## License

[MIT](LICENSE). The software and the data from other people in the app have their own licenses:
[THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
