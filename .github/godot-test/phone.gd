extends SceneTree
# Opens the phone project, looks at every hero and level, and plays a little with a thumb.

var bad := 0

func _initialize() -> void:
	run()

func shot(name_: String) -> void:
	await process_frame
	await process_frame
	root.get_texture().get_image().save_jpg("user://%s.jpg" % name_, 0.85)
	print("PICTURE %s %s" % [name_, ProjectSettings.globalize_path("user://%s.jpg" % name_)])

func check(what: String, ok: bool) -> void:
	print("MEASURE godot phone %s %s" % ["ok  " if ok else "FAIL", what])
	bad += 0 if ok else 1

func touch(at: Vector2, down: bool, finger: int) -> void:
	var e := InputEventScreenTouch.new()
	e.position = at
	e.pressed = down
	e.index = finger
	root.push_input(e)

func run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	for i in 10:
		await process_frame
	for i in 12:
		main._choose(1)
		main._travel(1)
		for k in 4:
			await process_frame
		var bones: Array = main.hero.find_children("*", "Skeleton3D", true, false)
		check("%s stands in %s" % [main.HEROES[main.who], main.level.title], bones.size() == 1 and main.hero._joint.has("leg_l") and main.level.room(Vector2(0, 3.4)) > 1.0)
		if i < 6:
			await shot("menu%d" % i)
	main.where = 1
	main._show_level()
	main.who = 2
	main._begin()
	for i in 20:
		await process_frame
	var from: Vector3 = main.hero.position
	touch(Vector2(200, 400), true, 0)
	var drag := InputEventScreenDrag.new()
	drag.index = 0
	drag.position = Vector2(200, 320)
	drag.relative = Vector2(0, -80)
	root.push_input(drag)
	for i in 25:
		await process_frame
	await shot("walk")
	check("the left thumb walks north", main.hero.position.z < from.z - 0.3)
	touch(Vector2(200, 320), false, 0)
	touch(main._hit.position + main._hit.size / 2.0, true, 1)
	var start := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start < 40000 and main.playing and main.felled < 2:
		await process_frame
	await shot("fight")
	check("striking fells creatures", main.felled >= 1)
	check("they strike back", main.hero.life < main.hero.most)
	touch(Vector2.ZERO, false, 1)
	main._end()
	await process_frame
	check("leaving goes back to the menu", main._menu.visible and main.foes.is_empty())
	main.queue_free()
	await process_frame
	# As a machine in somebody else's arcade.
	var room := Node3D.new()
	root.add_child(room)
	var eye := Camera3D.new()
	eye.position = Vector3(0, 0, 1.2)
	room.add_child(eye)
	eye.make_current()
	var screen = load("res://hellrift/arcade_screen.gd").new()
	room.add_child(screen)
	screen.play()
	await create_timer(3.0).timeout
	var pad := InputEventJoypadButton.new()
	pad.button_index = JOY_BUTTON_A
	pad.pressed = true
	Input.parse_input_event(pad)
	for i in 40:
		await process_frame
	check("button A starts it on the machine", screen.game.playing)
	check("it was read out of its own folder", RiftLevel.home == "res://hellrift")
	await shot("arcade")
	quit(bad)
