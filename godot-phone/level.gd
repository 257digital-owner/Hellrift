class_name RiftLevel
extends Node3D
## One of the six painted levels: its model, its light, and where on it anybody can walk.

## The folder all of this lies in, wherever it was put.
static var home := "res://"

const FILES := ["cathedral", "forge", "temple", "ruins", "crater", "throne"]

var title := ""
var doors: Array[Vector2] = []
var _ring := PackedVector2Array()
var _solids: Array = []
var _seas: Array[StandardMaterial3D] = []


static func open(which: int) -> RiftLevel:
	var all: Array = JSON.parse_string(FileAccess.get_file_as_string(home.path_join("levels/levels.json")))
	var d: Dictionary = all[which]
	var l := RiftLevel.new()
	l.title = d.name
	for p in d.ring:
		l._ring.append(Vector2(p[0], p[1]))
	for p in d.doors:
		l.doors.append(Vector2(p[0], p[1]))
	l._solids = d.solids
	var model: Node3D = load(home.path_join("levels/%s.glb" % d.file)).instantiate()
	l.add_child(model)
	for m: MeshInstance3D in model.find_children("*", "MeshInstance3D", true, false):
		for i in m.mesh.get_surface_count():
			var paint := m.mesh.surface_get_material(i) as StandardMaterial3D
			if paint == null:
				continue
			paint.vertex_color_use_as_albedo = true
			if m.name.begins_with("Sea"):
				l._seas.append(paint)
	l._light(d)
	return l


func _light(d: Dictionary) -> void:
	var tint := Color(d.sky[0], d.sky[1], d.sky[2])
	var air := Environment.new()
	air.background_mode = Environment.BG_COLOR
	air.background_color = Color(d.haze[0], d.haze[1], d.haze[2]).linear_to_srgb()
	air.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	air.ambient_light_color = tint.linear_to_srgb()
	air.ambient_light_energy = 0.75
	air.fog_enabled = true
	air.fog_light_color = air.background_color
	air.fog_density = 0.012
	var world := WorldEnvironment.new()
	world.environment = air
	add_child(world)
	var moon := DirectionalLight3D.new()
	moon.rotation_degrees = Vector3(-50, -40, 0)
	moon.light_color = Color(0.86, 0.88, 1.0)
	moon.light_energy = 0.9
	add_child(moon)
	for g in d.glows:
		_lamp(Vector3(g[0], g[1], g[2]), Color(g[3], g[4], g[5]).linear_to_srgb(), clampf(g[6] / 500000.0, 0.7, 4.0), g[7])
	for f in d.fires:
		_lamp(Vector3(f[0], 1.9, f[1]), Color(1.0, 0.6, 0.3), 1.3, 7.0)
		_brazier(Vector3(f[0], 0.0, f[1]))


func _lamp(at: Vector3, color: Color, energy: float, reach: float) -> void:
	var lamp := OmniLight3D.new()
	lamp.position = at
	lamp.light_color = color
	lamp.light_energy = energy
	lamp.omni_range = reach
	add_child(lamp)


func _brazier(at: Vector3) -> void:
	var iron := StandardMaterial3D.new()
	iron.albedo_color = Color(0.16, 0.14, 0.18)
	for part in [[0.07, 0.07, 1.0, 0.5], [0.36, 0.14, 0.3, 1.1]]:
		var c := CylinderMesh.new()
		c.top_radius = part[0]
		c.bottom_radius = part[1]
		c.height = part[2]
		c.radial_segments = 12
		c.material = iron
		var m := MeshInstance3D.new()
		m.mesh = c
		m.position = at + Vector3.UP * part[3]
		add_child(m)
	var fire := CPUParticles3D.new()
	var card := QuadMesh.new()
	card.size = Vector2(0.34, 0.34)
	var glow := StandardMaterial3D.new()
	glow.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glow.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glow.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	glow.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
	glow.vertex_color_use_as_albedo = true
	var round_ := GradientTexture2D.new()
	round_.fill = GradientTexture2D.FILL_RADIAL
	round_.fill_from = Vector2(0.5, 0.5)
	round_.fill_to = Vector2(0.5, 0.0)
	round_.width = 32
	round_.height = 32
	round_.gradient = Gradient.new()
	round_.gradient.colors = PackedColorArray([Color.WHITE, Color(1, 1, 1, 0)])
	glow.albedo_texture = round_
	card.material = glow
	fire.mesh = card
	fire.amount = 14
	fire.lifetime = 0.7
	fire.direction = Vector3.UP
	fire.spread = 10.0
	fire.gravity = Vector3.UP * 1.5
	fire.initial_velocity_min = 0.5
	fire.initial_velocity_max = 1.1
	fire.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
	fire.emission_sphere_radius = 0.16
	fire.color_ramp = Gradient.new()
	fire.color_ramp.colors = PackedColorArray([Color(1.0, 0.75, 0.3, 0.9), Color(1.0, 0.2, 0.02, 0.0)])
	fire.position = at + Vector3.UP * 1.3
	add_child(fire)


func _process(delta: float) -> void:
	for s in _seas:
		s.uv1_offset.y = fposmod(s.uv1_offset.y + delta * 0.02, 1.0)


## How much room there is at a place; less than nothing off the edge or inside something.
func room(p: Vector2) -> float:
	var near := INF
	for i in _ring.size():
		var q := Geometry2D.get_closest_point_to_segment(p, _ring[i], _ring[(i + 1) % _ring.size()])
		near = minf(near, p.distance_to(q))
	if not Geometry2D.is_point_in_polygon(p, _ring):
		near = -near
	for s in _solids:
		near = minf(near, p.distance_to(Vector2(s[0], s[1])) - s[2])
	return near


## As far towards a place as somebody can get, along the edge if there is one in the way.
func slide(from: Vector2, to: Vector2) -> Vector2:
	const WIDE := 0.42
	var at := to
	for i in 5:
		var gap := room(at) - WIDE
		if gap >= 0.0:
			return at
		var slope := Vector2(room(at + Vector2(0.02, 0)) - room(at - Vector2(0.02, 0)), room(at + Vector2(0, 0.02)) - room(at - Vector2(0, 0.02)))
		at += slope.normalized() * (0.003 - gap)
	return at if room(at) > WIDE - 0.03 else from


# The battle music, for as long as the level stands.
func _enter_tree() -> void:
	var music := AudioStreamPlayer.new()
	var song: AudioStreamOggVorbis = load(get_script().resource_path.get_base_dir() + "/sounds/battle.ogg")
	song.loop = true
	music.stream = song
	music.volume_db = -10.0
	music.autoplay = true
	add_child(music)
