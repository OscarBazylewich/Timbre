AUTOEQ STUDIO
=============

AutoEQ Studio is AutoEQ Local and EQ Switcher in one program, in its window (not in a browser).

The parts:
- Make an EQ (from AutoEQ Local): it makes an EQ that changes your headphones or IEMs to the sound of a target. It
  saves the EQ as the file that your EQ app uses, or "Use on device" puts the EQ directly on a device.
- Devices (from EQ Switcher): each of your playback devices has its EQ, and the EQ changes automatically. When you
  connect the dongle of your IEMs or your Bluetooth earbuds, their EQ is on. Your speakers can have no EQ. It
  is the same as the EQ for each device in Poweramp, for Windows.

All the functions of AutoEQ Local and EQ Switcher are in AutoEQ Studio.

The first time that you open Make an EQ, AutoEQ Studio copies your AutoEQ Local files. These are the settings, History,
EQs to compare, your targets and measurements, saved EQs and downloads. It copies them from an "AutoEQ Local" folder
next to its folder, or in Downloads. AutoEQ Local keeps its files.

AutoEQ Studio operates through Equalizer APO (https://sourceforge.net/projects/equalizerapo/), which processes the
sound. AutoEQ Studio tells APO which EQ to use for each device. When the active device changes, APO changes the EQ
automatically, also when AutoEQ Studio does not operate.


INSTALL IT (the usual procedure)
--------------------------------
"AutoEQ Studio Setup <version>.exe" installs AutoEQ Studio, the same as other Windows apps. It installs only for you,
without an administrator password (Equalizer APO lets each person on the PC change its settings). It goes in
AppData\Local\Programs\AutoEQ Studio. It adds a Start menu shortcut (and a desktop shortcut, if you select it). It also
adds an item in Settings > Apps > Installed apps, with its version and Uninstall.
The window uses Microsoft Edge WebView2 Runtime, which Windows 11 has. If it is missing, the app tells you where to
download it.
If Windows shows "Windows protected your PC" (the installer has no digital signature), click "More info". Then
click "Run anyway".
An installed copy keeps none of your files in the program folder (an update replaces that folder):
  Documents\AutoEQ Studio            your files (refer to YOUR FILES), the same for all copies
  AppData\Roaming\AutoEQ Studio      settings, History, EQs to compare, the backups that Load a backup keeps, the log
  AppData\Local\AutoEQ Studio        downloaded curves and the database lists (the app downloads them again if they
                                     are missing)
At the first start, the app puts the sample IEM and target in their folders. If you had version 1.7.17 or older, the
new version uses the same files and settings.
To move all your data from a different PC:
  1. On that PC, save a backup (Settings > Your files).
  2. On this PC, load that backup.
Update: start a newer Setup. It closes AutoEQ Studio first (or tells you to close it), and keeps your files and
settings.
Uninstall (Installed apps > AutoEQ Studio > Uninstall): it removes AutoEQ Studio from Start with Windows. It takes
AutoEQ Studio's line out of Equalizer APO's config.txt and turns back on the lines that it turned off. Then you select
if it also deletes your settings, History and downloaded curves. Documents\AutoEQ Studio always stays.
Only one AutoEQ Studio can operate at a time.

YOUR FILES
----------
Your targets and measurements (the files that Make an EQ uses) and saved EQs are in Documents\AutoEQ
Studio. Windows apps keep the files that you make in this folder (for example, Room EQ Wizard, Audacity or REAPER).
Each type of file has its folder:
  Targets         target curves                  Saved EQs     EQ files (Save filters)
  Measurements    curves of your headphones
                  and IEMs
You can put curve files in Targets or Measurements (in Explorer), and Make an EQ shows them in its lists. Add and
Use also put files there.
Settings > Your files shows the folder (Open the folder) and selects a different folder (Change). Change can move
your files to that folder. It does not replace a file: if a different file has the same name, the moved file gets
(2) after its name. Then the app starts again. Do not use a folder in the program folder of AutoEQ Studio, because
an update or a new copy can delete your files.
An old version of AutoEQ Studio kept them in its folder (inputs\target, inputs\measurement, output\).
The first time that Make an EQ opens, it can move them: Move them, Select a different folder, or Not at this time.
After Not at this time, the message shows again the next time. Backups from before and after this change use the
same names. So, each version can load them.

START IT
--------
Start AutoEQ Studio from the Start menu. It opens its window and puts an icon near the clock (the tray). If you cannot
see the icon, click the ^ arrow near the clock.
When you close the window, the app continues in the tray. Exit AutoEQ Studio is in the right-click menu of the icon.
If you start the app again while it operates, it only shows its window.

The top bar is also the title bar of the window. It has the screens (Make an EQ, Devices, Profiles, Settings). On the
right side, it has Guide (on Make an EQ), Help, and the buttons Minimize, Maximize and Close. If the window has
a small width, the screens and Guide show only their symbols (their names are in their tooltips).
You can go to each control with Tab (in the top bar, go to the screens with the arrow keys). In the tracer, Tab goes
only to the text boxes, the lists, the slider, and the buttons Open image, Remove image and Guide. You operate the
other controls of the tracer with the mouse, and some of its buttons also have keys (refer to TRACE A GRAPH). While you
use the keyboard, a line around a control shows that the keys operate this control. After you click with the mouse, the
line does not show. Each control has a name for a screen reader.

Guide: the 28 steps to make an EQ on Make an EQ (select, the settings, calculate, check, save, listen and more). With
Simple features, it has 16 steps. Each step highlights a part of the screen, tells you about it and shows it in a
short demo. In a demo, a pointer opens Find, types a name, selects a row and shows it on the graph. It also opens a
list and selects an item. Or it types the target adjustments while the target changes on the graph. A demo also shows
how the app calculates, and the curve with the EQ.
Before you calculate, the steps of the result show an example result from your files.
The card of the Guide has:
  - "3 of 28" at the top: a list of all the steps (Go to a step). Below the list: "Play all steps" (all the Guide,
    automatically) and the speed of the demos.
  - ✕ at the top right: it closes the Guide (also Esc).
  - Play again (R), Pause (P) and Stop demo.
  - Back / Next (the arrow keys) and Start again.
If you scroll while a demo plays, the demo waits. Continue scrolls to the step again. After a demo, the items that it
changed are as they were before it. A demo does not select, calculate, save or download. If the Animation effects
of Windows are off, a demo shows markers with numbers. The tracer has its Guide (on a sample graph).
Help: every setting and term (Q, shelf, rig, pre-amp…), and answers to common problems, with a search box.


ONLINE AND OFFLINE
------------------
Tick Offline in Settings to go offline, and remove the tick to go online again. When Offline has a tick,
AutoEQ Studio does not connect to the internet. It uses only the data on this PC: your files, the
curves that you downloaded and the database lists that it has. The links to websites are disabled. When it is online,
it can also use the internet (the online databases, the same as AutoEQ Local). The EQs of your devices change without
the internet, online and offline.


MAKE AN EQ
----------
The graph is at the left, with Filters below it. At the right are two tabs: Choose (the target, the measurement and the
EQ method) and Your result. Listen is at the bottom of the window.
- Target and Measurement (on Choose, a row for each): the files in the app, from A to Z. Numbers are in their
  sequence ("IEM 2" before "IEM 10"). An empty list says so in its box ("No targets: click Find or Add"). A
  measurement is a set: left and right, or more than one seating. Add adds files from this PC. Find (or the / key)
  searches the app, this PC and the online databases:
    - Preview shows a curve on the graph (dotted line). "Hide previews" removes the previews. The ✕ after a
      preview's name (above the graph) removes only that preview. An EQ that you keep to compare has a ✕ there
      too: it removes the EQ from "EQs to compare", with Undo.
    - Use selects the curve. Undo, at the bottom of the window, gives you the previous curve again.
    - ⋯ (in the rows of the app) has the other commands: Show files, Move to Measurement and Delete.
    - The tabs above the results show the number of items in each source.
    - Sources selects where Find looks, with a tab for each part. The parts are the folders of this PC (Add a
      folder), the online databases (on or off) and more squig.link databases. You add a squig.link database from a
      list or with its URL.
    - The results are from A to Z in each part. The Rig, Type and Source lists are from A to Z. They have a search
      box at the top: type a part of a name to find it.
  "Other measurements of this model" sorts all the measurements of your IEM for the target (Which measurement to
  use).
  Adjust (on the Target row) opens a window: tilt, bass, half-tilt, ear gain, treble and air, one row for each.
  Value: the two arrows beside the box (or ↑ ↓ and the mouse wheel in the box), and the graph shows each change. If
  you cannot see the graph, a copy of it shows on the page. Then Hz and Q (gray while the value is 0). Below the
  Target row, the app shows the adjustments that you made.
  "Clear adjustments" changes them to 0. "Save as a target" saves the adjusted target as your target and uses
  it. The adjustments go to 0, because they are in the new target. Undo, at the bottom of the window, gives you all
  of this again.
- The graph: your measurement (orange), the target (dashed line) and, after you calculate, the measurement with the
  EQ (purple). Below it, the EQ graph shows the EQ (pink: above 0 it adds gain, below 0 it removes gain). "Error
  without EQ": the difference between the measurement and the target with no EQ. Above the graph:
    - View: Frequency response, or Difference from target (the part that the EQ must correct: 0 dB is on the
      target).
    - Y range: Automatic, or 30 to 60 dB.
    - Channels: also the curve of each file. Files (when Channels is on): select which files show.
    - The names of the curves (below these controls): click a name to hide its curve, and click it again to show
      the curve. The copy of the graph has the same names. "With the EQ" shows only when the EQ changes the
      measurement (not for an EQ with no filters).
  When the pointer is on the graph, the graph shows its values at that position. The app does not calculate the
  error at the gray ends. If the app changed a target for a different rig, a band shows the possible error of that
  change.
  History (near the title of the graph) has the EQs that you saved or copied. Show opens one, and its ⋯ has Copy,
  Keep to compare and Remove from History.
- EQ method: first Your EQ app, for the two tabs. The EQ stays in its limits (the ⓘ after its label shows them),
  and Save writes its file. An EQ that is not in the list: the "Other" entries at the top. "Other parametric EQ, or
  not sure" has no limits. "Other graphic EQ" has 10, 15 or 31 bands, or your own bands (Settings › Limits ›
  Band frequencies). These save an Equalizer APO file.
  Then select how to make the EQ, on two tabs: Automatic or Manual (it opens on the tab that you selected last).
  Below the tabs: Settings (click to open or close it), then Calculate or Start.
  Automatic: Settings to try and Calculate. Settings to try shows the number of EQs that the app tries, and the time
  that is necessary on this PC. Its tooltip shows the settings.
  Best fit adds filters one at a time. It keeps the minimum number of filters for the same sound as the target. The
  same sound is a difference of 0.25 dB or less at all frequencies, as the ear hears it. The line below the numbers
  of the result tells you this. If the limits of your EQ app stop this, the line shows the error and its
  frequencies.
  For FxSound (1.2.14 or later), Best fit calculates one EQ for each band count (5, 10, 15, 20 and 31): select one
  in Number of filters. With 5 or 10 bands, set each band of FxSound to the frequency in Your result.
  Manual: you make the EQ. Start from: an empty EQ, a copy of the selected EQ, an EQ file, pasted filters or a
  device's profile. An EQ file can be from Equalizer APO, AutoEq, squig.link, Room EQ Wizard ("Export filter settings
  as text") or Peace (a preset). An empty EQ: click Start, or Add filter (beside Start) for its first filter. An EQ
  file: click Import an EQ file and select the file. Pasted filters: paste the lines in the Filters box (below Start
  from), then click Start. A copy of the selected EQ or a device's profile starts when you select it. The manual EQ
  is in Your result, the same as a calculated EQ. So, all the parts of Your result work for it.
  A measurement and a target are optional (if you select them, the graph shows your IEM with the EQ, and its error).
  On Manual, Settings has only the fit range and Saved files: a manual EQ has no other setting.
  A calculation in progress continues when you start a manual EQ: its progress and Cancel stay in the card. When it
  ends, the manual EQ stays in Your result, and the calculated EQ is in "EQs that you made".
  The app reads files as Equalizer APO plays them (a shelf at its corner frequency moves to its center frequency, a
  slope becomes its Q). An EQ here has peaking filters and shelf filters. So, the app removes other filter types, a
  graphic EQ or a convolution, and it tells you.
  If the EQ started from a profile, Use on device › Update puts it into that profile again. "Edit in Make an EQ" in
  Profiles does the same. If a device has that profile on, each change goes into the profile while you edit. Use on
  device can also put a result into a profile that you have (Update a profile).
  Close (on the right side of its title) shows the result that was there before the manual EQ, or no result. If you
  changed the EQ, it stays in "EQs that you made", and you can open it again. If it is empty, it closes. If it has no
  changes, it closes, and Undo in the message can open it again.
- Settings (in EQ method, click to open or close it): all the settings, in four parts: Fit, Limits, Saved files
  and Computer. The app sets default values for your files. Each label is above its box. Point at "default" after
  a value to see how the app set it. A value that you change shows "custom", and ↺ makes it default again.
  "Revert to defaults" sets every setting of Settings back to its default (Your EQ app stays), and Undo gives you
  your settings again. In a number box that you clicked, ↑ ↓ or the mouse wheel change the value by one step.
  All lists are from A to Z (numbers in their sequence). A list with more than 15 items (Your EQ app, the Source
  list of Find, …) opens with a search box at the top. The "Other" entries of Your EQ app stay at its top.
  Settings › Computer › Sample rate: select the rate of the device that plays the EQ (48000 at first). It
  changes only the highest treble.
- Your result:
    - The error, the pre-amp, the maximum gain and the maximum Q.
    - "EQs that you made": open a different EQ that you made.
    - A calculated EQ shows only with the measurement that it was made for. If you select another measurement, the
      EQ leaves Your result and the graph. Select the first measurement again, and it is back, with your changes.
      A manual EQ stays.
    - "Number of filters": the best result for each number of filters. For FxSound, the list has one result for
      each band count ("10 bands"). "All results" shows each result that the app tried, with a grid of the error
      for each filter count and maximum Q (not for FxSound).
    - The filters, to edit, as a graphic EQ. Each slider shows the gain of its filter from 0 dB, on a dB scale: drag
      it, or type the gain in the box above it. Under each slider, a knob sets the frequency and a knob sets the Q:
      drag it up or down, or type the number in the box under it. It also has Undo all. ✕ removes a filter (Undo is
      in the message). When the filters are on the screen and the graph is not, a copy of the graph is in a corner of
      the page. The copy is not on the control that you change. If you clear "Show the graph while you edit", the copy
      does not show. The ✕ of the copy clears it too (Undo is in the message). Drag the copy to move it, and drag its
      edge to change its size. The app keeps this position and size. Double-click its title for the automatic
      position and size.
    - File name, then:
    Save filters       writes the files that your EQ app uses into the Saved EQs folder
    Copy               copies the filters to the clipboard, as Equalizer APO text
    Use on device      makes this EQ a new profile of a device and enables it on that device (refer to Devices). The
                       devices that are not connected are in "Other devices".
    Update a profile   (in the menu of Use on device) puts the EQ into a profile that you have. The profiles that a
                       device has on are first. The profile keeps its name and its devices. The message tells you
                       when each device uses the new EQ (a maximum of 3 names for each group, and the number of
                       other devices). It has Undo.
    Keep to compare    adds it to the EQs to compare of this IEM (on the graph as a dashed line, and in Listen)
  The EQ graph (below the graph) also edits the filters. Each filter has a handle there, with its number from the
  sliders, on its curve at its frequency:
    - Drag a handle left or right to change its frequency.
    - Drag it up or down to change its gain.
    - Turn the mouse wheel on it to change its Q.
    - Right-click it for Peak, Low shelf, High shelf and Remove (the On tick box under a slider disables a filter).
    - Double-click where there is no handle to add a filter.
  The curves, the numbers, the sliders and Listen change while you drag. The scale does not change until you release
  the handle. If a device uses the EQ (after Use on device, or a profile from "Edit in Make an EQ"), each change goes
  to that device while you edit, in all apps. Then Undo changes (at the right of the filters' tools) puts back the EQ
  from before your changes.
- Listen: listen to the EQ through your IEM or headphone. Start with a low volume. Play plays music (short, the app
  makes it, and it starts again at the end). It can also play pink noise, white noise, a sweep, a tone (the graph
  shows its frequency) or your audio file. You hear it through the version that you select: EQ off, the selected EQ
  (edited) or one of your EQs to compare. Keys 1-9 change the version.
  Same level gives them all the same loudness. So, you compare the EQ, not the volume.
  Blind test shows the versions as A, B, C… in a random sequence. Listen to each. Then click "This one sounds best"
  while your favorite plays: the names show, with the version that you picked. "Try again" mixes them again and
  counts how often you picked each version. End test shows the names again.
  If the active device has its EQ on (Devices), you also hear that EQ: Listen tells you, with "Disable it".


TRACE A GRAPH (Trace a graph image, in the menu of Add)
----------------------------------------------------------
If the measurement of an IEM or headphone is only an image, use the tracer. The image can be a data sheet, or a
screenshot from a website. Open, drag or paste (Ctrl+V) the image, and it becomes a measurement or a target. If you
paste or drag an image on Make an EQ, the tracer also opens with it. The tabs 1 Axes, 2 Trace and 3 Save show one
step at a time.
1. Axes: the app finds the grid lines and reads the numbers on the axes with the text reader of Windows. The two red
   lines (dB) and the two blue lines (Hz) are on grid lines, with their values. Check them on the image. If a
   value is not correct, drag the line to a different grid line or type the value.
2. Trace: Trace automatically finds a curve (click it again for the next curve: left, right …), or click a curve to
   trace it. Draw (manually), Erase (a box), Smooth, Undo and Redo correct small areas. The tracer
   connects the spaces in dashed or dotted curves. Each curve has a name (L, R): together, the curves are one device.
3. Save: select the type of the graph in "The graph shows". The 4 types are a measurement, a target line, and each of
   them as the difference from a target ("compensated"). For a difference from a target, also select that target in
   "Target of the graph". The tracer then adds the target to the curves. The add button is Add as measurement (the
   curves become the measurement that you use) or Add as target. Save .txt makes a file for other apps.
The app sets the default color tolerance, points per octave and range to save for the image.
The tracer always reads the labels and follows the curves as accurately as possible (about 1 s). A value
that you change shows "custom" (↺ makes it default again; "Revert to defaults" does this for all your values).
Keys: T D E H the tools, A Trace automatically, S Smooth, F Show all, + and - zoom, Delete clears the curve,
Ctrl+Z undo. The mouse wheel zooms, and the right button (or Space) moves the image. On a touch screen, two fingers
zoom and move the image. With one finger, a tap traces and a finger that moves drags.
A graph from a website: some databases do not let other programs download their files. Find shows "trace from
website ↗" for their entries (measurements and targets). For such an entry, Trace opens the website in your browser,
and the app waits for a screenshot of the graph. If a website does not let the app download an entry, the app also
uses images for the other entries of that database. After 7 days, the app tries to download again.
Site target adjustments (like tilt or bass) are captured in the screenshot.
  1. Maximize your browser for better accuracy, and close any popups over the graph. If this entry isn't shown,
     select it from the site's list. For an entry of a target, show only the target on the graph of the website.
  2. Press Win+Shift+S and drag over the graph. Or click Screenshot on the site to save it to Downloads.
  3. The tracer traces the image automatically and shows the curve on the image, on 3 Save. If a curve goes
     above or below the grid near an end of the frequency axis, the measurement does not include that part. The text
     on 3 Save gives the frequencies.
  4. Verify the curve against the image, then click Add as measurement. For an entry of a target or an entry from
     Find a target, the tracer tells you to click Add as target. If the tracer cannot trace the image, it shows the
     step that you must correct.
If Windows has no text reader for your language, you type the values (Settings > Time & language > Language: add
English with its "optical character recognition").


IF YOU USED EQ SWITCHER
-----------------------
At its first start, AutoEQ Studio copies these items from EQ Switcher:
  - The profiles.
  - The profiles of each device, and the profile that is on.
  - The hotkey and the notification setting.
Then:
1. Click "Add AutoEQ Studio to APO" (the bar at the top). This disables the EQ Switcher line in APO's config.txt
   and adds the AutoEQ Studio line. So, only one app changes the EQs. Add to APO can also disable "Start with
   Windows" in EQ Switcher, and close EQ Switcher if it is open. The two tick boxes are selected at first.
2. If you want AutoEQ Studio to start when Windows starts, enable Start with Windows in its Settings.
Add to APO cannot close some previous versions of EQ Switcher, and it tells you this. Close EQ Switcher from its tray
icon ("Quit"). While EQ Switcher operates, it keeps the hotkey. AutoEQ Studio gets the hotkey when EQ Switcher
closes.


ADD AUTOEQ STUDIO TO APO (one time)
-----------------------------------
1. Install Equalizer APO on each device that must have an EQ:
   a. In APO's Configurator, select the devices.
   b. Restart Windows.
   AutoEQ Studio tells you when a device does not have APO (and opens the Configurator). Do this also for a device
   that you connect for the first time (for example, a new USB DAC).
2. Click "Add AutoEQ Studio to APO" (the bar at the top). It makes a copy of config.txt
   (config.txt.autoeq-studio-backup). Then it adds one line to APO's config.txt, which gives each device the EQ that
   you selected for it.
   - The enabled lines in config.txt operate for all devices, together with the EQ of each device. An example is an
     "Include:" of an EQ file that you change manually. So, Add to APO can disable them (# at the start: it does
     not delete lines).
   - It can add the EQ files that config.txt uses as profiles (not the files that you have as profiles). The EQ file
     that is on becomes the EQ of the active device.
   Settings > "Remove AutoEQ Studio from APO" removes its line, and enables the lines that it disabled.


PROFILES AND DEVICES
--------------------
A profile is a copy of an EQ file in the Equalizer APO format. The EQ file can be:
  - An "Equalizer APO" file from Make an EQ (Import starts in the Saved EQs folder of AutoEQ Studio, or of AutoEQ
    Local).
  - ParametricEQ.txt from AutoEq.
  - A file exported from squig.link.
  - A file that you saved in the Editor of APO.
Use on device does this in one step, from the result of Make an EQ. The profiles are in APO's config folder ("AutoEQ
Studio\profiles"). So, if you change the file that you imported, the profile does not change: import it again.
Import EQ files and Open the profiles folder are above the table of Profiles. The row of each profile has the buttons
Edit in Make an EQ, Rename and Delete.
"Edit in Make an EQ" opens the profile there as a manual EQ. If a device has the profile on, each change of
its filters goes into the profile while you edit, and Undo changes puts back the EQ from before. If not, Use on
device › Update puts it into the profile again, and its devices keep it. A device with its EQ off to compare uses
the change when its EQ is on again. If Equalizer APO uses AutoEQ Studio, all other connected devices with Equalizer
APO use the change immediately.
"Update a profile" of Use on device puts the EQ of a result into a profile that you have.
Rename gives the profile a different name. Its file in the folder of Equalizer APO gets that name too,
and so does the file in the From column, if it is still there. Delete deletes the file in the
folder of Equalizer APO, after a message.

Devices: your playback devices, with their Windows names ("Headset (EarPods)"), connected devices first, from A to Z.
A green dot: active. Purple: connected. Gray: not connected.
Select a device to give it profiles ("Add a profile": a profile, Import EQ files or Make an EQ). Then select the
profile that is on, or Off. The ✕ of a profile removes it from the device (Undo is in the message near the ✕).
The button before the ✕ gives the profile a different name, as Rename in Profiles does.
Rename (near the name of the device) gives the device your name for it ("Dongle – KZ"). All screens
show this name.
Remove (after Rename) removes a device that is not connected from Devices. Its profiles stay in Profiles, and the
message has Undo. A device in the Windows list shows again when you connect it, with no profiles and with its EQ off.
The line below its EQ tells you if Equalizer APO uses the EQ (✓ in green). If APO does not use it, a warning bar
shows the cause: AutoEQ Studio gets this information from Equalizer APO. Check again shows all that it found.
A device can have more than one profile (for example, a USB-C dongle that you use with different IEMs). Select one
from the menu of the tray icon or with the hotkey.

AutoEQ Studio keeps each device in its list after the first time, until you remove it. So, a device can have its
EQ before you connect it. Windows shows Bluetooth earbuds as two devices (music, and "Hands-Free" for the
microphone). AutoEQ Studio uses them as one device, and its EQ is on for the two.


THE TRAY ICON
-------------
Blue: an EQ is on for the active device. Gray: no EQ. Put the pointer on the icon to see which EQ. Right-click the
icon to open its menu:
  - Open AutoEQ Studio (in bold: a click on the icon does this).
  - The active device, its profiles and Off (click one to change to it).
  - Exit AutoEQ Studio.
A notification tells you which EQ is on when a different device becomes active or when you change the EQ. In
Settings, you can disable the notifications.

Hotkey (Settings, Ctrl+Alt+E at first): it goes to the next profile of the active device, then Off, in all programs.
If Windows does not accept a key (a different program uses it), Settings tells you: select a different key.

On/off hotkey (Settings, Ctrl+Alt+Space at first): it disables the EQ of the active device. Then you can compare
the EQ with no EQ, on all sound. When you press the hotkey again, it enables the EQ again (the menu of the tray icon
also has it: "EQ off, to compare").
With "Match loudness when EQ is off" (on at first), "off" has the same loudness as the EQ, with a lower volume. The
app measures the loudness as Listen does: pink noise, as the ear hears it. So, the EQ is not better only because it
has more loudness. The notification shows the difference in dB. This is for each "off": "Off" in Devices and in
the tray also has the loudness of the EQ that the device had on last (the line below "Off" shows the pre-amp).
Without "Match loudness when EQ is off", each "off" is no EQ, with no other change.
The app does not save this condition: if you select an EQ for the device, or start AutoEQ Studio again, the EQ is
on again. When the EQ is off, a bar at the top of the window shows it, with "Enable it again". If no EQ is on, the
hotkey enables the last EQ of the device.

"Match loudness of a device's profiles" (Settings, off at first): all the profiles of a device have the same
loudness. The app decreases the volume of each profile to the loudness of the profile with the least loudness. So,
when you go from one profile to the next, you compare the sound, not the volume. The files of the profiles do not
change. One profile with a large negative pre-amp decreases the volume of all the profiles of that device.

Features (Settings): how much of the app shows. Simple shows the usual steps: select the files, calculate, save or
use the EQ, and listen. Advanced shows all the features. Custom shows the features that you tick in "Select
features". That window has the tick box "Hidden features use their default values", ticked at the start. Ticked, a
hidden feature works with its default values, and your values come back when the feature shows again or you clear
the box. Not ticked, a hidden feature keeps its values. A new installation starts with Simple. An installation that
you had before shows all the features.

Start with Windows (Settings): the app starts in the tray when Windows starts. Startup apps in Task Manager shows it
as "AutoEQ Studio". An item with the name "pythonw" there is from EQ Switcher, and Add to APO can disable it.

In the tray, the app uses a little memory: its window is not loaded. When you close the window to the tray, the app
releases the memory of the window after 30 s.


BACKUP
------
Settings > Your files: "Save a backup" writes one .zip with all your data. It has the devices, their profiles and EQ
files, the settings of Make an EQ, History and EQs to compare. It also has your targets, measurements and
saved EQs. It does not keep the curves from the online databases: the app downloads them again when you use them.

"Load a backup" puts the data on this PC or on a new PC. First, it saves the data that is there at that time (in
AppData\Roaming\AutoEQ Studio\backups). Then it replaces the files that have the same names, it deletes no other
files, and it starts AutoEQ Studio again.


LIMITS
------
AutoEQ Studio knows the output device, not the item that is connected to it. For Windows, two IEMs on the same dongle
or headphone jack are one device. Give that device a profile for each IEM. Then change the profile with the tray icon or
the hotkey.


CHECK EQUALIZER APO
-------------------
Devices › a device: the line below its EQ shows if APO uses the EQ of that device ("Check again" checks it
again). It shows if APO reads the AutoEQ Studio file, finds the device and loads its EQ. It also shows the other
items that config.txt loads for all devices. It does not change your settings.
It uses Benchmark.exe of Equalizer APO (in its folder). Benchmark.exe sends a test sound through your APO settings, as
if a device plays it, and it can show the result. It does not change your settings. The file switcher.txt of
AutoEQ Studio has the id of each device.
To do this manually for a device with the id {d3bfcd09-…}, use this command line:
    "C:\Program Files\EqualizerAPO\Benchmark.exe" -l 2 --guid "{d3bfcd09-…}" -v --nopause
"Matching pattern" with that id, then the filters of the EQ, shows that the device uses the EQ.


FILES
-----
AppData\Roaming\AutoEQ Studio   your settings (settings.json) and the log (app.log, each line with its date): the
                                errors, if there are errors. Its eq folder has the settings of Make an EQ, History
                                (history.json) and EQs to compare (listen.json). It also has the source of each file
                                (sources.json: its rig)
AppData\Local\AutoEQ Studio     the curves from the online databases and the database lists. Find shows these curves in
                                Online databases (Use uses the copy here), and not again in This PC
(Your targets, measurements and saved EQs: Documents\AutoEQ Studio, refer to YOUR FILES.)
In APO's config folder (usually C:\Program Files\EqualizerAPO\config):
  AutoEQ Studio\switcher.txt   one "Device:" part for each device, with its EQ (AutoEQ Studio writes it again after each
                               change)
  AutoEQ Studio\profiles\      your profiles
  config.txt                   AutoEQ Studio adds one line: Include: AutoEQ Studio\switcher.txt


THE LOOK OF THE WINDOW
----------------------
The window is light or dark, the same as Windows (Settings > Personalization > Colors), and it changes when
Windows changes. With a Windows contrast theme (Settings > Accessibility > Contrast themes), the window uses the
colors of that theme.
