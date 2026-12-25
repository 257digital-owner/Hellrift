extends Node3D
## Pick a hero and a level, walk about, and fight what comes. Left thumb walks, right thumb looks
## round, the big button strikes. On a computer: WASD, the mouse held down, and J.

## A game is over: how many waves it lasted and how many were felled.
signal finished(waves: int, felled: int)
## The player wants to leave: Esc, or B on a controller, on the first screen.
signal left

const HEROES := ["Ravager", "Stormcaller", "Sunfist", "Gravewright", "Duskstalker", "Aegisborn", "Briarkin", "Pyrewitch", "Dawnsworn", "Bogweaver", "Longspear", "Veilblade"]
const GAME := "https://257digital-owner.github.io/Hellrift/"
const GOLD := Color(0.96, 0.77, 0.38)

## Whether the stick, the keys and the buttons are for this game just now.
var listening := true
var hero: RiftFigure
var level: RiftLevel
var foes: Array[RiftFigure] = []
var who := 8
var where := 0
var playing := false
var wave := 0
var felled := 0

var _eye: Camera3D
var _yaw := PI
var _pitch := -0.30
var _stick := Vector2.ZERO
var _stick_from := Vector2.ZERO
var _stick_finger := -1
var _look_finger := -1
var _strike_finger := -1
var _fallen := 0.0

var _ui: CanvasLayer
var _menu: Control
var _hud: Control
var _name: Label
var _place: Label
var _life: ProgressBar
var _news: Label
var _ring: Panel
var _knob: Panel
var _hit: Panel


func _ready() -> void:
	RiftLevel.home = (get_script() as Script).resource_path.get_base_dir()
	_eye = Camera3D.new()
	_eye.fov = 62.0
	add_child(_eye)
	_eye.make_current()
	_build_screens()
	_show_level()
	_show_hero()


func _show_level() -> void:
	if level:
		level.queue_free()
	level = RiftLevel.open(where)
	add_child(level)
	_place.text = level.title


func _show_hero() -> void:
	if hero:
		hero.queue_free()
	hero = RiftFigure.from(RiftLevel.home.path_join("heroes/%s.glb" % HEROES[who].to_lower()))
	hero.position = Vector3(0, 0, 3.4)
	add_child(hero)
	_name.text = HEROES[who]


func _begin() -> void:
	playing = true
	wave = 0
	felled = 0
	_fallen = 0.0
	_yaw = PI
	_show_hero()
	hero.yaw = PI
	_menu.hide()
	_hud.show()
	_next_wave()


func _end() -> void:
	finished.emit(wave, felled)
	playing = false
	for f in foes:
		f.queue_free()
	foes.clear()
	_show_hero()
	_hud.hide()
	_menu.show()


func _next_wave() -> void:
	wave += 1
	hero.life = minf(hero.life + 30.0, hero.most)
	for i in mini(2 + wave, 6):
		var great := wave % 3 == 0 and i == 0
		var kind: String = "riftbrute" if great else ["skeleton", "hag"][i % 2]
		var f := RiftFigure.from(RiftLevel.home.path_join("creatures/%s.glb" % kind), 1.3 if great else 0.95)
		f.most = (140.0 if great else 60.0) * (1.0 + 0.12 * wave)
		f.life = f.most
		f.speed = 2.1 if great else 2.6 + 0.2 * (i % 3)
		var door := level.doors[(i + wave) % level.doors.size()]
		f.position = Vector3(door.x + 0.3 * i, 0, door.y)
		add_child(f)
		foes.append(f)
	_news.text = "Wave %d" % wave


## The same for keys and a controller.
func _buttons(delta: float) -> void:
	if playing:
		var turn := Input.get_joy_axis(0, JOY_AXIS_RIGHT_X)
		if absf(turn) > 0.2:
			_yaw -= turn * 2.4 * delta
		if Input.is_action_just_pressed("ui_cancel"):
			_end()
	elif Input.is_action_just_pressed("ui_left"):
		_choose(-1)
	elif Input.is_action_just_pressed("ui_right"):
		_choose(1)
	elif Input.is_action_just_pressed("ui_up"):
		_travel(-1)
	elif Input.is_action_just_pressed("ui_down"):
		_travel(1)
	elif Input.is_action_just_pressed("ui_accept") or Input.is_joy_button_pressed(0, JOY_BUTTON_A):
		_begin()
	elif Input.is_action_just_pressed("ui_cancel"):
		left.emit()


func _strikes() -> bool:
	return _strike_finger >= 0 or listening and (Input.is_physical_key_pressed(KEY_J) or Input.is_action_pressed("ui_accept") or Input.is_joy_button_pressed(0, JOY_BUTTON_A))


func _process(delta: float) -> void:
	delta = minf(delta, 0.05)
	if listening:
		_buttons(delta)
	if not playing:
		# Turning slowly, to be looked at.
		hero.yaw += delta * 0.6
		hero.tick(delta)
		hero.position.z = 1.9
		_eye.position = Vector3(0.0, 1.25, 6.4)
		_eye.look_at(Vector3(0.0, 0.45, 1.9))
		return
	var walk := _stick + (Input.get_vector("ui_left", "ui_right", "ui_up", "ui_down") if listening else Vector2.ZERO)
	for k in [[KEY_A, Vector2.LEFT], [KEY_D, Vector2.RIGHT], [KEY_W, Vector2.UP], [KEY_S, Vector2.DOWN]]:
		if listening and Input.is_physical_key_pressed(k[0]):
			walk += k[1]
	# The way the camera looks is up on the screen.
	var way := walk.limit_length().rotated(-_yaw + PI)
	hero.go(way, level, delta)
	if _strikes() and hero.strike():
		var near := _nearest(Vector2(hero.position.x, hero.position.z), 4.0)
		if near:
			hero.face(Vector2(near.position.x - hero.position.x, near.position.z - hero.position.z))
	if hero.tick(delta):
		_blow()
	_creatures(delta)
	_life.value = hero.life / hero.most * 100.0
	if not hero.alive:
		_fallen += delta
		_news.text = "You have fallen.  Wave %d, %d felled" % [wave, felled]
		if _fallen > 3.5:
			_end()
			return
	_follow(delta)


func _nearest(from: Vector2, within: float) -> RiftFigure:
	var best: RiftFigure = null
	for f in foes:
		var d := from.distance_to(Vector2(f.position.x, f.position.z))
		if f.alive and d < within:
			best = f
			within = d
	return best


func _blow() -> void:
	var from := Vector2(hero.position.x, hero.position.z)
	var ahead := Vector2(sin(hero.yaw), cos(hero.yaw))
	for f in foes:
		var to := Vector2(f.position.x, f.position.z) - from
		if f.alive and to.length() < 2.6 and (to.length() < 1.2 or to.normalized().dot(ahead) > 0.1):
			f.hurt(26.0)
			var push := level.slide(Vector2(f.position.x, f.position.z), Vector2(f.position.x, f.position.z) + to.normalized() * 0.35)
			f.position = Vector3(push.x, 0, push.y)
			if not f.alive:
				felled += 1


func _creatures(delta: float) -> void:
	var at := Vector2(hero.position.x, hero.position.z)
	var up := 0
	for f in foes:
		if not f.alive:
			f.tick(delta)
			continue
		up += 1
		var to := at - Vector2(f.position.x, f.position.z)
		var way := Vector2.ZERO
		if to.length() > 1.5 and not f.striking():
			way = to.normalized()
			for o in foes:
				var off := Vector2(f.position.x - o.position.x, f.position.z - o.position.z)
				if o != f and o.alive and off.length() < 1.1:
					way += off.normalized() * 0.7
		elif to.length() <= 1.6 and hero.alive:
			f.strike()
		f.go(way.limit_length(), level, delta)
		f.face(to, delta * 6.0)
		if f.tick(delta, 1.5) and to.length() < 2.0:
			hero.hurt(7.0)
	if up == 0 and hero.alive:
		for f in foes:
			f.queue_free()
		foes.clear()
		_next_wave()


func _follow(delta: float) -> void:
	var look := Vector3(sin(_yaw) * cos(_pitch), sin(_pitch), cos(_yaw) * cos(_pitch))
	var to := hero.position + Vector3.UP * 1.45 - look * 4.3
	to.y = maxf(to.y, 0.4)
	_eye.position = _eye.position.lerp(to, 1.0 - exp(-delta * 14.0))
	_eye.look_at(_eye.position + look)


func _input(event: InputEvent) -> void:
	if not playing:
		return
	if event is InputEventScreenTouch:
		var wide := get_viewport().get_visible_rect().size
		if event.pressed:
			if event.position.distance_to(_hit.position + _hit.size / 2.0) < 80.0:
				_strike_finger = event.index
			elif event.position.y < 70.0:
				return
			elif event.position.x < wide.x * 0.45 and _stick_finger < 0:
				_stick_finger = event.index
				_stick_from = event.position
				_ring.position = event.position - _ring.size / 2.0
			elif _look_finger < 0:
				_look_finger = event.index
		else:
			if event.index == _stick_finger:
				_stick_finger = -1
				_stick = Vector2.ZERO
			if event.index == _look_finger:
				_look_finger = -1
			if event.index == _strike_finger:
				_strike_finger = -1
		_knob.position = _ring.position + _ring.size / 2.0 - _knob.size / 2.0
	elif event is InputEventScreenDrag:
		if event.index == _stick_finger:
			_stick = ((event.position - _stick_from) / 70.0).limit_length()
			_knob.position = _ring.position + _ring.size / 2.0 - _knob.size / 2.0 + _stick * 60.0
		elif event.index == _look_finger or event.index == _strike_finger:
			_yaw -= event.relative.x * 0.006
			_pitch = clampf(_pitch - event.relative.y * 0.004, -1.1, 0.25)


# ---- what is on the screen

func _round(wide: float, color: Color) -> Panel:
	var p := Panel.new()
	var s := StyleBoxFlat.new()
	s.bg_color = color
	s.set_corner_radius_all(int(wide / 2.0))
	s.set_border_width_all(3)
	s.border_color = GOLD
	p.add_theme_stylebox_override("panel", s)
	p.size = Vector2.ONE * wide
	p.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return p


func _button(text: String, on: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.add_theme_font_size_override("font_size", 26)
	b.custom_minimum_size = Vector2(64, 56)
	b.pressed.connect(on)
	return b


func _label(size_: int, color := Color.WHITE) -> Label:
	var l := Label.new()
	l.add_theme_font_size_override("font_size", size_)
	l.add_theme_color_override("font_color", color)
	l.add_theme_color_override("font_outline_color", Color.BLACK)
	l.add_theme_constant_override("outline_size", 8)
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	return l


func _row(name_: Label, back: Callable, on: Callable) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.alignment = BoxContainer.ALIGNMENT_CENTER
	name_.custom_minimum_size = Vector2(430, 0)
	row.add_child(_button(" < ", back))
	row.add_child(name_)
	row.add_child(_button(" > ", on))
	return row


func _build_screens() -> void:
	_ui = CanvasLayer.new()
	add_child(_ui)
	# The lettering is set here and not in the project, which would want it before it is imported.
	var letters := Theme.new()
	letters.default_font = load(RiftLevel.home.path_join("CrimsonText-SemiBold.ttf"))
	_menu = Control.new()
	_menu.theme = letters
	_menu.set_anchors_preset(Control.PRESET_FULL_RECT)
	_ui.add_child(_menu)
	var top := _label(64, GOLD)
	top.text = "HELLRIFT"
	top.set_anchors_preset(Control.PRESET_TOP_WIDE)
	top.offset_top = 10
	_menu.add_child(top)
	var low := VBoxContainer.new()
	low.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	low.grow_vertical = Control.GROW_DIRECTION_BEGIN
	low.offset_bottom = -12
	_menu.add_child(low)
	_name = _label(38, GOLD)
	_place = _label(24)
	low.add_child(_row(_name, func(): _choose(-1), func(): _choose(1)))
	low.add_child(_row(_place, func(): _travel(-1), func(): _travel(1)))
	var last := HBoxContainer.new()
	last.alignment = BoxContainer.ALIGNMENT_CENTER
	last.add_theme_constant_override("separation", 18)
	last.add_child(_button("   Play   ", _begin))
	last.add_child(_button(" The full game ", func(): OS.shell_open(GAME)))
	low.add_child(last)

	_hud = Control.new()
	_hud.theme = letters
	_hud.set_anchors_preset(Control.PRESET_FULL_RECT)
	_hud.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hud.hide()
	_ui.add_child(_hud)
	_life = ProgressBar.new()
	_life.position = Vector2(20, 18)
	_life.size = Vector2(280, 26)
	_life.show_percentage = false
	var red := StyleBoxFlat.new()
	red.bg_color = Color(0.75, 0.1, 0.12)
	_life.add_theme_stylebox_override("fill", red)
	_hud.add_child(_life)
	_news = _label(28, GOLD)
	_news.set_anchors_preset(Control.PRESET_TOP_WIDE)
	_news.offset_top = 12
	_news.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_hud.add_child(_news)
	var out := _button(" Leave ", _end)
	out.set_anchors_preset(Control.PRESET_TOP_RIGHT)
	out.offset_left = -120
	out.offset_top = 8
	out.offset_right = -16
	_hud.add_child(out)
	_ring = _round(150, Color(0.05, 0.03, 0.1, 0.3))
	_knob = _round(64, Color(0.05, 0.03, 0.1, 0.7))
	_hit = _round(130, Color(0.35, 0.08, 0.05, 0.8))
	var word := _label(26, GOLD)
	word.text = "STRIKE"
	word.set_anchors_preset(Control.PRESET_FULL_RECT)
	word.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_hit.add_child(word)
	for p in [_ring, _knob, _hit]:
		_hud.add_child(p)
	get_viewport().size_changed.connect(_lay_out)
	_lay_out()


func _lay_out() -> void:
	var s := get_viewport().get_visible_rect().size
	_ring.position = Vector2(60, s.y - 210)
	_knob.position = _ring.position + (_ring.size - _knob.size) / 2.0
	_hit.position = Vector2(s.x - 190, s.y - 180)


func _choose(by: int) -> void:
	who = posmod(who + by, HEROES.size())
	_show_hero()


func _travel(by: int) -> void:
	where = posmod(where + by, RiftLevel.FILES.size())
	_show_level()
