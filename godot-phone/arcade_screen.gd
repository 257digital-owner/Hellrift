class_name HellriftScreen
extends MeshInstance3D
## Hellrift on the screen of an arcade machine. Put this node where the screen is and call play() when
## somebody steps up. It makes a flat 16 by 9 mesh if it has none.

signal game_finished(waves: int, felled: int)
signal player_left

@export var picture := Vector2i(1280, 720)

var game: Node


func _ready() -> void:
	var view := SubViewport.new()
	view.size = picture
	# Its own light and its own camera, apart from the arcade's.
	view.own_world_3d = true
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(view)
	var folder: String = (get_script() as Script).resource_path.get_base_dir()
	game = (load(folder.path_join("main.tscn")) as PackedScene).instantiate()
	game.listening = false
	view.add_child(game)
	game.finished.connect(func(waves: int, felled: int) -> void: game_finished.emit(waves, felled))
	game.left.connect(func() -> void:
		stop()
		player_left.emit())
	if mesh == null:
		var flat := QuadMesh.new()
		flat.size = Vector2(1.6, 0.9)
		mesh = flat
	var glass := StandardMaterial3D.new()
	glass.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	glass.albedo_texture = view.get_texture()
	material_override = glass


## From now on the stick and the buttons are the game's. Hold your own player still meanwhile.
func play() -> void:
	# The press that started the machine is not meant for the game as well.
	await get_tree().create_timer(0.4).timeout
	game.listening = true


func stop() -> void:
	game.listening = false
