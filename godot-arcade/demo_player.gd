extends CharacterBody3D
## Someone to walk up to the cabinet with, for this demo only. WASD or arrows; the mouse looks round.

const SPEED := 3.5

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
		rotate_y(-event.relative.x * 0.005)


func _physics_process(_delta: float) -> void:
	var x := float(Input.is_physical_key_pressed(KEY_D) or Input.is_key_pressed(KEY_RIGHT)) - float(Input.is_physical_key_pressed(KEY_A) or Input.is_key_pressed(KEY_LEFT))
	var z := float(Input.is_physical_key_pressed(KEY_S) or Input.is_key_pressed(KEY_DOWN)) - float(Input.is_physical_key_pressed(KEY_W) or Input.is_key_pressed(KEY_UP))
	velocity = transform.basis * Vector3(x, 0.0, z).limit_length() * SPEED
	move_and_slide()
