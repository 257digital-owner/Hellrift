extends SceneTree
# Opens the demo room, walks the player up to the cabinet, presses E and waits for Hellrift to close.

func _initialize() -> void:
	run()

func run() -> void:
	var room: Node = load("res://demo_room.tscn").instantiate()
	root.add_child(room)
	var cabinet: Node = room.get_node("HellriftCabinet")
	var player: Node3D = room.get_node("Player")
	cabinet.game_finished.connect(func(s: float) -> void:
		print("MEASURE godot: Hellrift closed after %.0f s, paused=%s muted=%s" % [s, paused, AudioServer.is_bus_mute(0)])
		quit(0 if not paused and not AudioServer.is_bus_mute(0) else 1))
	for i in 20:
		await process_frame
	print("MEASURE godot: prompt far away: %s" % cabinet.get_node("Prompt").visible)
	player.position.z = 0.1
	for i in 30:
		await physics_frame
	print("MEASURE godot: prompt close by: %s" % cabinet.get_node("Prompt").visible)
	await process_frame
	root.get_texture().get_image().save_jpg("user://room.jpg", 0.85)
	print("ROOM " + ProjectSettings.globalize_path("user://room.jpg"))
	var e := InputEventKey.new()
	e.keycode = KEY_E
	e.pressed = true
	Input.parse_input_event(e)
	for i in 5:
		await process_frame
	print("MEASURE godot: playing: %s paused: %s" % [cabinet.is_playing(), paused])
	if not cabinet.is_playing():
		quit(1)
