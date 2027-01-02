# blender -b --python tools/workshop/truth.py -- COCKPIT.glb COLOR.webp DETAIL.webp OUT.png [round_mm] [grain] [stops]
# One of our insides, from the seat, drawn with light that is followed properly. What the game draws is measured against this.
import bpy,sys,math
a=sys.argv[sys.argv.index('--')+1:]; glb,col,det,out=a[:4]; bev=float(a[4]) if len(a)>4 else 0.0; grain=float(a[5]) if len(a)>5 else 0.0
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=glb)
for o in bpy.data.objects:
    if o.type=='MESH':
        k=o.get('size',1.0)/32767.0
        for v in o.data.vertices: v.co*=k
        for l in o.data.uv_layers:
            m=max((max(abs(x.uv[0]),abs(x.uv[1])) for x in l.data),default=1)
            if m>4: print('UV packed',o.name,m)
C=bpy.data.images.load(col); D=bpy.data.images.load(det); D.colorspace_settings.name='Non-Color'; C.alpha_mode='CHANNEL_PACKED'; D.alpha_mode='CHANNEL_PACKED'
for m in bpy.data.materials:
    m.use_nodes=True; t=m.node_tree; t.nodes.clear(); o=t.nodes.new('ShaderNodeOutputMaterial'); N=t.nodes.new; L=t.links.new
    n=m.name.split('.')[0]
    if n=='canopy_glass':
        g=N('ShaderNodeBsdfTransparent'); g.inputs[0].default_value=(.93,.95,.94,1); L(g.outputs[0],o.inputs[0]); continue
    b=N('ShaderNodeBsdfPrincipled'); L(b.outputs[0],o.inputs[0])
    if n=='screen':
        b.inputs['Base Color'].default_value=(.004,.005,.006,1); b.inputs['Roughness'].default_value=.12; b.inputs['Emission Color'].default_value=(.01,.05,.04,1); b.inputs['Emission Strength'].default_value=.6; continue
    c=N('ShaderNodeTexImage'); c.image=C; d=N('ShaderNodeTexImage'); d.image=D
    L(c.outputs[0],b.inputs['Base Color']); L(c.outputs[1],b.inputs['Roughness']); L(d.outputs[1],b.inputs['Metallic'])
    s=N('ShaderNodeSeparateColor'); L(d.outputs[0],s.inputs[0]); k=N('ShaderNodeCombineColor'); L(s.outputs[0],k.inputs[0]); L(s.outputs[1],k.inputs[1]); k.inputs[2].default_value=1
    q=N('ShaderNodeNormalMap'); L(k.outputs[0],q.inputs['Color']); last=q.outputs[0]
    if bev>0:
        e=N('ShaderNodeBevel'); e.samples=8; e.inputs['Radius'].default_value=bev/1000; 
        v=N('ShaderNodeVectorMath'); v.operation='ADD'; g=N('ShaderNodeNewGeometry'); w=N('ShaderNodeVectorMath'); w.operation='SUBTRACT'
        L(e.outputs[0],w.inputs[0]); L(g.outputs['True Normal'],w.inputs[1]); L(w.outputs[0],v.inputs[0]); L(last,v.inputs[1]); u=N('ShaderNodeVectorMath'); u.operation='NORMALIZE'; L(v.outputs[0],u.inputs[0]); last=u.outputs[0]
    if grain>0:
        z=N('ShaderNodeTexNoise'); z.inputs['Scale'].default_value=1400; z.inputs['Detail'].default_value=3; tc=N('ShaderNodeTexCoord'); L(tc.outputs['Object'],z.inputs['Vector'])
        h=N('ShaderNodeBump'); h.inputs['Strength'].default_value=grain; h.inputs['Distance'].default_value=.0006; L(z.outputs[0],h.inputs['Height']); L(last,h.inputs['Normal']); last=h.outputs[0]
    L(last,b.inputs['Normal'])
w=bpy.data.worlds.new('w'); bpy.context.scene.world=w; w.use_nodes=True; t=w.node_tree; sky=t.nodes.new('ShaderNodeTexSky')
try: sky.sky_type='MULTIPLE_SCATTERING'
except Exception: pass
sky.sun_elevation=math.radians(38); sky.sun_rotation=math.radians(40); sky.sun_intensity=.6; sky.altitude=1500
t.links.new(sky.outputs[0],t.nodes['Background'].inputs[0]); t.nodes['Background'].inputs[1].default_value=.10
c=bpy.data.cameras.new('c'); o=bpy.data.objects.new('c',c); bpy.context.collection.objects.link(o); o.rotation_euler=(math.radians(74),0,math.radians(180)); c.sensor_fit='VERTICAL'; c.angle=math.radians(64); c.clip_start=.03
s=bpy.context.scene; s.camera=o; s.render.engine='CYCLES'; s.cycles.samples=96; s.cycles.use_denoising=True; s.render.resolution_x=1600; s.render.resolution_y=900; s.render.filepath=out; s.view_settings.view_transform='AgX'; s.view_settings.exposure=float(a[6]) if len(a)>6 else 0
p=bpy.context.preferences.addons['cycles'].preferences
try:
    p.compute_device_type='METAL'; p.get_devices()
    for d in p.devices: d.use=True
    s.cycles.device='GPU'
except Exception as e: print('cpu',e)
bpy.ops.render.render(write_still=True)
