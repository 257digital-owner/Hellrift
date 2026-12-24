HELLRIFT ARCADE CABINET - Godot 4.3 or newer

TRY IT
1. Unzip everything into one folder. hellrift.exe has to stay beside project.godot.
2. In Godot: Import, choose project.godot, press F5.
3. Walk up to the cabinet (WASD) and press E. Hellrift opens full screen.
4. Esc on Hellrift's hero screen closes it and brings you back.
   From inside a fight: pause, Save and quit, then Esc.

PUT IT IN YOUR OWN GAME
1. Copy hellrift_cabinet.tscn, hellrift_cabinet.gd, screen.jpg and hellrift.exe into your project's
   top folder (next to project.godot).
2. Drag hellrift_cabinet.tscn into your level.
3. Put your player's body in the group "player".
4. When you export, copy hellrift.exe beside your game's own .exe. Godot does not do this for you.

GOOD TO KNOW
- The program runs on Windows only. Elsewhere the cabinet opens the web version in the browser.
- Your game is paused and silent while Hellrift is open, and goes on by itself afterwards.
- The cabinet sends the signals game_started and game_finished(seconds).
- Hellrift saves its heroes in save.json beside hellrift.exe.
- Windows may warn about an unknown publisher the first time, because the file is not signed.

PROMPT.txt is something to paste to Claude if you want help fitting it into your game.
Source code: https://github.com/257digital-owner/Hellrift
