import bpy
def ir():
    w=bpy.context.window_manager.windows[0]
    for ar in w.screen.areas:
        if ar.type=='VIEW_3D':
            sp=ar.spaces[0]; sp.shading.type='MATERIAL'; sp.overlay.show_overlays=False; r3=sp.region_3d; r3.view_rotation=(.7071,.7071,0,0); r3.view_perspective='PERSP'; r3.view_location=(0,0,1.25); r3.view_distance=2.6
            rg=[r for r in ar.regions if r.type=='WINDOW'][0]
            with bpy.context.temp_override(window=w,screen=w.screen,area=ar,region=rg): bpy.ops.screen.animation_play()
            break
bpy.app.timers.register(ir,first_interval=2)
