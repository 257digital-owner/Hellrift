class_name HellriftCabinet
extends StaticBody3D
## An arcade cabinet that starts Hellrift.
##
## Put hellrift_cabinet.tscn in a level. When a body in the group "player" comes close and presses
## the key, Hellrift opens full screen on top of this game. This game waits, silent and paused,
## and goes on when Hellrift is closed (Esc on Hellrift's hero screen).

signal game_started
signal game_finished(seconds: float)

## The program, looked for beside the exported game first and then in the project's own folder.
@export var program := "hellrift.exe"
## The key that starts it.
@export var key: Key = KEY_E
## The group whoever walks up has to be in.
@export var player_group := "player"
## Opened in the browser wherever the program cannot run (anything but Windows). Empty for nothing.
@export var web_page := "https://257digital-owner.github.io/Hellrift/"

var _pid := -1
var _since := 0
var _near := 0
var _was_paused := false
var _was_muted := false
var _was_fps := 0
var _was_mouse := Input.MOUSE_MODE_VISIBLE

@onready var _prompt: Label3D = $Prompt
@onready var _watch: Timer = $Watch


func _ready() -> void:
	# It has to go on watching while everything else is paused.
	process_mode = Node.PROCESS_MODE_ALWAYS
	_prompt.text = "Press %s to play" % OS.get_keycode_string(key)
	_prompt.hide()
	$Reach.body_entered.connect(_on_body.bind(1))
	$Reach.body_exited.connect(_on_body.bind(-1))
	_watch.timeout.connect(_look)


func is_playing() -> bool:
	return _pid > 0


## Where the program is, or nothing if it is missing.
func find_program() -> String:
	for folder in [OS.get_executable_path().get_base_dir(), ProjectSettings.globalize_path("res://")]:
		var path: String = folder.path_join(program)
		if FileAccess.file_exists(path):
			return path
	return ""


## Starts Hellrift. Returns whether it could.
func play() -> bool:
	if is_playing():
		return false
	if OS.get_name() != "Windows":
		return not web_page.is_empty() and OS.shell_open(web_page) == OK
	var path := find_program()
	if path.is_empty():
		push_error("Hellrift: %s is neither beside the game nor in the project folder" % program)
		return false
	_pid = OS.create_process(path, ["--arcade"])
	if _pid <= 0:
		push_error("Hellrift: Windows would not start %s" % path)
		_pid = -1
		return false
	_since = Time.get_ticks_msec()
	_was_paused = get_tree().paused
	_was_muted = AudioServer.is_bus_mute(0)
	_was_fps = Engine.max_fps
	_was_mouse = Input.mouse_mode
	get_tree().paused = true
	AudioServer.set_bus_mute(0, true)
	# Next to nothing is drawn meanwhile, so the machine is Hellrift's.
	Engine.max_fps = 5
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	_watch.start()
	game_started.emit()
	return true


func _look() -> void:
	if OS.is_process_running(_pid):
		return
	_watch.stop()
	_pid = -1
	get_tree().paused = _was_paused
	AudioServer.set_bus_mute(0, _was_muted)
	Engine.max_fps = _was_fps
	Input.mouse_mode = _was_mouse
	DisplayServer.window_move_to_foreground()
	game_finished.emit((Time.get_ticks_msec() - _since) / 1000.0)


func _on_body(body: Node3D, change: int) -> void:
	if body.is_in_group(player_group):
		_near += change
		_prompt.visible = _near > 0


func _unhandled_key_input(event: InputEvent) -> void:
	if _near > 0 and not get_tree().paused and event.is_pressed() and not event.is_echo() and event.keycode == key:
		get_viewport().set_input_as_handled()
		play()
