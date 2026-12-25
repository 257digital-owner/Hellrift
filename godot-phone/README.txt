HELLRIFT FOR GODOT - phone, computer and arcade machine

ON YOUR PHONE
1. Unzip this into a folder, for example Documents/Hellrift-Godot-Phone.
2. Open Godot, tap Import, and choose project.godot in that folder.
3. Wait while it imports the models. The first time takes a few minutes.
4. Tap Play (the triangle at the top).

PLAY
Pick a hero and a level with the arrows and tap Play. Left thumb walks, right thumb looks round, the
STRIKE button strikes. Creatures come in waves that grow.

WHAT IS IN IT
heroes/      the twelve heroes as 3D models with joints
creatures/   a skeleton, a hag and an ogre
levels/      the six levels, and levels.json: where one can walk, the doors, the fires and the lights
figure.gd    makes a model walk, strike and fall
level.gd     puts up a level and says where there is ground
main.gd      the screens, the camera, the controls and the waves

This is a start to build on, not the whole of Hellrift: that is written in Rust, and has the skills,
the loot, the town and the story. "The full game" on the first screen opens it.
Source code: https://github.com/257digital-owner/Hellrift
The lettering is Crimson Text, under the Open Font License (OFL.txt).

CONTROLS
Touch: left thumb moves, right thumb turns, STRIKE strikes.
Keyboard: arrows or WASD move, J, Space or Enter strikes, Esc goes back.
Controller: left stick moves, right stick turns, A strikes, B goes back.
First screen: left and right choose the hero, up and down the level, A or Enter plays.

ON AN ARCADE MACHINE
1. Copy this whole folder into the arcade project as res://hellrift, without its project.godot.
2. Put a MeshInstance3D where the machine's screen is and give it hellrift/arcade_screen.gd.
3. Call play() on it when somebody steps up, and hold your own player still.
4. player_left means they are done (Esc or B on the first screen). game_finished(waves, felled) is the score.
It is plain GDScript and starts no other program.
