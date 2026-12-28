class_name RiftFigure
extends Node3D
## A hero or a creature that walks, strikes and falls. The models have joints and no animations, so
## the joints are turned here: legs and arms swing with the ground covered, a blow is drawn back and
## whipped through.

const REACH := 2.0

var speed := 4.0
var life := 100.0
var most := 100.0
var yaw := 0.0
var alive := true

var _bones: Skeleton3D
var _joint := {}
var _walk := 0.0
var _run := 0.0
var _swing := 0.0
var _reel := 0.0
var _fall := 0.0


static func from(path: String, tall := 1.0) -> RiftFigure:
	var f := RiftFigure.new()
	var model: Node3D = load(path).instantiate()
	f.add_child(model)
	f.scale = Vector3.ONE * tall
	var found := model.find_children("*", "Skeleton3D", true, false)
	if not found.is_empty():
		f._bones = found[0]
		for b in f._bones.get_bone_count():
			f._joint[f._bones.get_bone_name(b)] = b
	return f


## Moves over the ground, as far as `level` lets it. `way` is no longer than 1.
func go(way: Vector2, level: RiftLevel, delta: float) -> void:
	if not alive:
		return
	var was := Vector2(position.x, position.z)
	var to := was
	if _swing <= 0.0 or _swing > 0.6:
		to = level.slide(was, was + way * speed * delta)
	position = Vector3(to.x, 0.0, to.y)
	var gone := was.distance_to(to)
	_walk += gone * 2.1
	var goal: float = clampf(gone / maxf(delta, 0.001) / speed, 0.0, 1.0)
	_run = lerpf(_run, goal, 1.0 - exp(-delta * 12.0))
	if way.length() > 0.1:
		face(way, delta * 12.0)


func face(way: Vector2, share := 1.0) -> void:
	yaw = lerp_angle(yaw, atan2(way.x, way.y), clampf(share, 0.0, 1.0))


func _strike() -> bool:
	if not alive or _swing > 0.0:
		return false
	_swing = 0.001
	return true


func striking() -> bool:
	return _swing > 0.0


## Returns true once, in the frame in which a blow lands.
func tick(delta: float, secs := 0.55) -> bool:
	var landed := false
	if _swing > 0.0:
		var was := _swing
		_swing += delta / secs
		landed = was < 0.34 and _swing >= 0.34
		if _swing >= 1.0:
			_swing = 0.0
	_reel = maxf(_reel - delta * 4.0, 0.0)
	if not alive:
		_fall = minf(_fall + delta * 1.8, 1.0)
	_pose()
	return landed


func _hurt(amount: float) -> void:
	if not alive:
		return
	life -= amount
	_reel = 1.0
	if life <= 0.0:
		life = 0.0
		alive = false


func _turn(bone: String, by: Vector3) -> void:
	if _joint.has(bone):
		_bones.set_bone_pose_rotation(_joint[bone], Quaternion.from_euler(by))


func _pose() -> void:
	rotation = Vector3(-PI * 0.47 * ease(_fall, 0.4), yaw, 0.0)
	position.y = 0.12 * _fall
	if _bones == null:
		return
	var s := sin(_walk)
	var c := cos(_walk)
	var breath := sin(Time.get_ticks_msec() * 0.002) * 0.02
	# Forward is a negative turn about x.
	_turn("leg_l", Vector3(-0.62 * s * _run, 0, 0))
	_turn("leg_r", Vector3(0.62 * s * _run, 0, 0))
	_turn("shin_l", Vector3((0.45 + 0.45 * c) * _run, 0, 0))
	_turn("shin_r", Vector3((0.45 - 0.45 * c) * _run, 0, 0))
	# Drawn back, whipped through, and home again.
	var back := smoothstep(0.0, 0.20, _swing) * (1.0 - smoothstep(0.24, 0.40, _swing))
	var through := smoothstep(0.24, 0.40, _swing) * (1.0 - smoothstep(0.62, 1.0, _swing))
	_turn("arm_r", Vector3(-0.38 * s * _run - 2.1 * back - 0.75 * through, 0, -0.35 * back + 0.45 * through))
	_turn("forearm_r", Vector3(-0.25 * _run - 1.2 * back - 0.1 * through, 0, 0))
	_turn("arm_l", Vector3(0.38 * s * _run + 0.4 * back - 0.4 * through, 0, 0.05 + breath))
	_turn("forearm_l", Vector3(-0.25 * _run, 0, 0))
	_turn("chest", Vector3(0.10 * _run - 0.12 * back + 0.30 * through - 0.22 * _reel + breath, 0.10 * s * _run - 0.55 * back + 0.55 * through, 0))
	_turn("head", Vector3(-0.20 * _reel, 0.45 * back - 0.45 * through, 0))
	_turn("cape", Vector3(0.40 * _run + 0.04 * sin(_walk * 2.0), 0, 0))
	_turn("skirt", Vector3(0.18 * _run, 0, 0))
	position.y += absf(c) * 0.035 * _run


func strike() -> bool:
	var done := _strike()
	if done:
		_say("swing1")
	return done


func hurt(amount: float) -> void:
	var before := life
	_hurt(amount)
	if before > 0.0:
		_say("hit1" if life > 0.0 else "fallen")


func _say(what: String) -> void:
	if not is_inside_tree():
		return
	var voice := AudioStreamPlayer.new()
	voice.stream = load(get_script().resource_path.get_base_dir() + "/sounds/" + what + ".ogg")
	voice.volume_db = -6.0
	voice.finished.connect(voice.queue_free)
	add_child(voice)
	voice.play()
