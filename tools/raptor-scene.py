"""Open the actual game airframe, textures and flight deck in a packed Blender scene.

blender -b -t 2 --factory-startup -P tools/raptor-scene.py -- OUT.blend [cockpit.glb] [projector folder] [attitude folder] [dogfight folder]
The projector folder adds level flight and a turn. The optional attitude folder
adds the dive and the climb from the recovery replay. The dogfight folder
adds the opening pass, the first lead solution and an optional downward look.
Each projector folder can also contain a sheet of live instrument readings per pose.
"""
from math import tan
from pathlib import Path
import re
import sys

import bpy
import bmesh
from mathutils import Matrix, Vector

root = Path(__file__).resolve().parents[1] / "core/assets/models"
args = sys.argv[sys.argv.index("--")+1:]
out = Path(args[0]).resolve()
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = 'METRIC'
scene.render.resolution_x,scene.render.resolution_y = 1600,900
scene.render.resolution_percentage = 100
scene.render.engine = 'CYCLES'
scene.cycles.samples = 16
scene.cycles.use_denoising = True
scene.world = bpy.data.worlds.new('Daylight')
scene.world.use_nodes = True
world=scene.world.node_tree
# Bright horizon across the canopy and cooler overhead illumination.
sky=world.nodes.new('ShaderNodeTexCoord')
up=world.nodes.new('ShaderNodeSeparateXYZ')
ramp=world.nodes.new('ShaderNodeValToRGB')
ramp.color_ramp.elements[0].color=(.096,.21,.39,1)
ramp.color_ramp.elements[1].color=(.035,.07,.14,1)
ramp.color_ramp.elements.new(.18).color=(.36,.57,.81,1)
ramp.color_ramp.elements.new(.43).color=(.85,.95,1.0,1)
ramp.color_ramp.elements.new(.52).color=(.42,.61,.77,1)
world.links.new(sky.outputs['Normal'],up.inputs[0])
world.links.new(up.outputs['Z'],ramp.inputs[0])
world.links.new(ramp.outputs[0],world.nodes.get('Background').inputs[0])
scene.view_settings.look='AgX - Medium High Contrast'


def texture(stem, kind):
    image=bpy.data.images.load(str(root / (stem+'_'+kind+'.webp')))
    if kind=='detail':
        image.colorspace_settings.name='Non-Color'
    image.alpha_mode='CHANNEL_PACKED'
    image.pack()
    image.filepath='//'+image.name
    return image


def load(title,path,stem):
    before=set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path),import_pack_images=True)
    added=set(bpy.data.objects)-before
    collection=bpy.data.collections.new(title)
    scene.collection.children.link(collection)
    for obj in added:
        for old in list(obj.users_collection):
            old.objects.unlink(obj)
        collection.objects.link(obj)
        if obj.type=='EMPTY':
            obj.empty_display_size=.025
    color,detail=texture(stem,'color'),texture(stem,'detail')
    for material in {m for o in added if o.type=='MESH' for m in o.data.materials if m}:
        material.use_nodes=True
        nodes=material.node_tree.nodes
        link=material.node_tree.links.new
        bsdf=next(n for n in nodes if n.type=='BSDF_PRINCIPLED')
        if 'glass' in material.name:
            canopy=stem=='f15'
            bsdf.inputs['Base Color'].default_value=(.58,.37,.13,1) if canopy else (.75,.9,.83,1)
            bsdf.inputs['Transmission Weight'].default_value=.50 if canopy else .65
            bsdf.inputs['Roughness'].default_value=.06
            bsdf.inputs['Alpha'].default_value=.49 if canopy else .17
            bsdf.inputs['Metallic'].default_value=.32 if canopy else 0
            bsdf.inputs['Coat Weight'].default_value=.85 if canopy else .22
            material.diffuse_color=(.45,.25,.1,.5) if canopy else (.18,.32,.28,.2)
            continue
        base=nodes.new('ShaderNodeTexImage')
        base.image=color
        base.location=(-560,300)
        link(base.outputs['Color'],bsdf.inputs['Base Color'])
        link(base.outputs['Alpha'],bsdf.inputs['Roughness'])
        fine=nodes.new('ShaderNodeTexImage')
        fine.image=detail
        fine.location=(-560,-65)
        link(fine.outputs['Alpha'],bsdf.inputs['Metallic'])
        # Blue is occlusion in the runtime atlas. Preserve XY relief and
        # supply a forward normal for the material preview.
        split=nodes.new('ShaderNodeSeparateColor')
        split.location=(-280,-95)
        normal=nodes.new('ShaderNodeCombineColor')
        normal.location=(-90,-95)
        normal.inputs[2].default_value=1
        link(fine.outputs['Color'],split.inputs[0])
        for i in (0,1): link(split.outputs[i],normal.inputs[i])
        bump=nodes.new('ShaderNodeNormalMap')
        bump.location=(100,-95)
        link(normal.outputs[0],bump.inputs['Color'])
        link(bump.outputs['Normal'],bsdf.inputs['Normal'])
    return added


shell=load('01   Airframe',root/'f15_lod0.glb','f15')
eye=next(o.location.copy() for o in shell if o.name=='loc_eye')
for obj in shell:
    if obj.name=='canopy':
        # The external LOD is normally rendered with a shallow proxy tub.
        # Fit its bubble over the full-size flight deck, tapering the adjustment
        # down to zero at the sill. Keep the shipped shape as the Basis.
        obj.shape_key_add(name='Basis')
        fit=obj.shape_key_add(name='Flight deck clearance')
        for point in fit.data:
            x,y,z=point.co+obj.location
            f=min(1,max(0,(-y-6.55)/.63))
            h=min(1,max(0,(z-.52)/.56))
            point.co.y-=.412*f*h
        fit.value=1
    if obj.name=='pilot':
        # Keep the helmet, mask and visor above the collar. The detailed
        # flight deck already has a seated body, arms and gloved hands.
        mesh=bmesh.new()
        mesh.from_mesh(obj.data)
        below=[v for v in mesh.verts if v.co.z < eye.z-.16]
        bmesh.ops.delete(mesh,geom=below,context='VERTS')
        mesh.to_mesh(obj.data)
        mesh.free()
    if obj.name in ('seat','cockpit_tub'):
        obj.hide_viewport=obj.hide_render=True
    obj.name='Airframe / '+obj.name
deck=load('02   Pilot station',Path(args[1]).resolve() if len(args)>1 else root/'cockpit.glb','cockpit')
for obj in deck:
    if obj.parent is None:
        obj.location+=eye
    if obj.name=='hud_frame':
        bevel=obj.modifiers.new('Edge roundover','BEVEL')
        bevel.width=.0008
        bevel.segments=3
        bevel.limit_method='ANGLE'
    obj.name='Pilot / '+obj.name


def camera(name,at,to,lens):
    data=bpy.data.cameras.new(name)
    obj=bpy.data.objects.new(name,data)
    scene.collection.objects.link(obj)
    obj.location=at
    obj.rotation_euler=(Vector(to)-Vector(at)).to_track_quat('-Z','Y').to_euler()
    data.lens,data.clip_start=lens,.015
    return obj


camera('Pilot eye',eye+Vector((0,-.105,-.026)),eye+Vector((0,-1,-.07)),20)
camera('Combiner assembly',eye+Vector((.24,.035,.039)),eye+Vector((0,-.57,-.048)),31)
scene.camera=camera('Flight line',(-15,-20,7.6),(.6,-.44,.08),43)
sun=bpy.data.lights.new('Morning','SUN')
sun.energy,sun.angle=4.5,.12
lamp=bpy.data.objects.new('Morning',sun)
lamp.rotation_euler=(.66,-.48,-.27)
scene.collection.objects.link(lamp)


def in_blender(triple):
    # The renderer reverses glTF X. Blender maps glTF +Z to -Y.
    x,y,z=triple
    return Vector((-x,-z,y))


def luminous(name,rgb,strength):
    material=bpy.data.materials.new(name)
    material.use_nodes=True
    material.diffuse_color=(*rgb,1)
    nodes=material.node_tree.nodes
    nodes.clear()
    output=nodes.new('ShaderNodeOutputMaterial')
    source=nodes.new('ShaderNodeEmission')
    source.inputs['Color'].default_value=(*rgb,1)
    source.inputs['Strength'].default_value=strength
    output.location.x=260
    material.node_tree.links.new(source.outputs[0],output.inputs['Surface'])
    # A virtual image must not light the panel or leave a shadow.
    material.cycles.emission_sampling='NONE'
    return material,source


def optical_object(view,name,data,material):
    obj=bpy.data.objects.new(name,data)
    data.materials.append(material)
    view.collection.objects.link(obj)
    obj.parent=view.camera
    for ray in ('shadow','diffuse','glossy','volume_scatter'):
        setattr(obj,'visible_'+ray,False)
    return obj


def outside(view,path,width,height,pixel):
    image=bpy.data.images.load(str(path))
    assert tuple(image.size)==(width,height)
    image.pack()
    image.filepath='//'+image.name
    material,light=luminous('Outside / '+view.name,(1,1,1),1)
    tex=material.node_tree.nodes.new('ShaderNodeTexImage')
    tex.image=image
    tex.location.x=-320
    material.node_tree.links.new(tex.outputs['Color'],light.inputs['Color'])
    plane=bpy.data.meshes.new('Horizon')
    w,h=width*pixel*15,height*pixel*15
    plane.from_pydata([(-w,-h,-30),(w,-h,-30),(w,h,-30),(-w,h,-30)],[],[(0,1,2,3)])
    uv=plane.uv_layers.new()
    for corner,at in zip(uv.data,[(0,0),(1,0),(1,1),(0,1)]):
        corner.uv=at
    optical_object(view,'Outside / '+view.name,plane,material)


# Only the emissive pages vary between saved moments. Keep the physical
# flight deck and every screen mesh shared, with a material per instance.
screens={o.name.removeprefix('Pilot / '):o for o in deck if o.name.startswith('Pilot / screen_')}
assert len(screens)==6
if len(args)>2:
    for obj in screens.values():
        bpy.data.collections['02   Pilot station'].objects.unlink(obj)
        scene.collection.objects.link(obj)


def instruments(view,folder,name):
    table=folder/(name+'.screens')
    if table.exists():
        rows=[line.split() for line in table.read_text().splitlines()]
        faces={word:tuple(map(float,rect)) for word,*rect in rows}
        assert faces.keys()==screens.keys()
        sheet=bpy.data.images.load(str(folder/(name+'-panel.png')),check_existing=True)
        sheet.pack()
        sheet.filepath='//'+sheet.name
    for key,original in screens.items():
        obj=original.copy()
        obj.name=view.name+' / '+key
        view.collection.objects.link(obj)
        if not table.exists():
            continue
        x,y,w,h=faces[key]
        assert 0<=x<x+w<=1 and 0<=y<y+h<=1
        material,light=luminous(obj.name,(1,1,1),.68)
        nodes=material.node_tree.nodes
        link=material.node_tree.links.new
        uv=nodes.new('ShaderNodeTexCoord')
        uv.location.x=-860
        scale=nodes.new('ShaderNodeVectorMath')
        scale.operation='MULTIPLY_ADD'
        scale.location.x=-640
        # Blender's UV origin is the bottom left, the renderer's the top left.
        scale.inputs[1].default_value=(w,h,1)
        scale.inputs[2].default_value=(x,1-y-h,0)
        tex=nodes.new('ShaderNodeTexImage')
        tex.location.x=-370
        tex.image=sheet
        link(uv.outputs['UV'],scale.inputs[0])
        link(scale.outputs[0],tex.inputs['Vector'])
        link(tex.outputs['Color'],light.inputs['Color'])
        obj.material_slots[0].link='OBJECT'
        obj.material_slots[0].material=material
        if name=='1-cockpit':
            original.material_slots[0].link='OBJECT'
            original.material_slots[0].material=material


def projection(folder,name,title,phosphor):
    rows=[list(map(float,line.split())) for line in (folder/(name+'.hud')).read_text().splitlines()]
    w,h,fov=rows[0]
    pixel=2*tan(fov/2)/h
    pos,right,up,front=map(in_blender,rows[1:5])
    view=bpy.data.scenes.new(title)
    view.collection.children.link(bpy.data.collections['02   Pilot station'])
    view.collection.objects.link(lamp)
    view.world=scene.world
    view.render.engine='CYCLES'
    view.render.resolution_x,view.render.resolution_y=int(w),int(h)
    view.render.resolution_percentage=100
    view.cycles.samples=32
    view.cycles.use_denoising=False
    view.view_settings.view_transform='Standard'
    data=bpy.data.cameras.new(title)
    data.sensor_fit='VERTICAL'
    data.lens=data.sensor_height/(2*tan(fov/2))
    data.clip_start=.05
    view.camera=bpy.data.objects.new('Eye / '+title,data)
    view.collection.objects.link(view.camera)
    pose=Matrix((right,up,-front)).transposed().to_4x4()
    assert abs(pose.determinant()-1)<1e-5
    pose.translation=pos
    view.camera.matrix_world=pose
    outside(view,folder/(name+'-outside.png'),w,h,pixel)
    instruments(view,folder,name)
    # A long virtual throw fixes the angles for this pose. The strokes are
    # real editable splines, with one object per intensity, never a decal.
    artwork={}
    for x,y,u,v,width,power in rows[5:]:
        if power<=0: continue
        if power not in artwork:
            label=f'{title} / {power:.3f}'
            curve=bpy.data.curves.new(label,'CURVE')
            curve.dimensions='3D'
            curve.bevel_depth=10*pixel
            curve.bevel_resolution=2
            curve.use_fill_caps=True
            ink,_=luminous(label,phosphor,power*1.15)
            obj=optical_object(view,'HUD / '+label,curve,ink)
            obj.location.z=-20
            artwork[power]=curve
        path=artwork[power].splines.new('POLY')
        path.points.add(1)
        # A stop in a number is a zero-length line with round caps. Give it
        # depth along its own ray so Cycles draws the cap at the same pixel.
        extra=.01 if (x,y)==(u,v) else 0
        for point,a,b,dz in zip(path.points,(x,u),(y,v),(0,extra)):
            unit=pixel*(20+dz)
            point.co=((a-w/2)*unit,(h/2-b)*unit,-dz,1)
            point.radius=width
    count=sum(len(c.splines) for c in artwork.values())
    assert count==sum(row[5]>0 for row in rows[5:])
    # Only the bottom of the combiner remains in view when checking the panel.
    assert count>(0 if name=='look-down' else 100)
    print(title,len(rows)-5,'projected segments',len(artwork),'intensities')


if len(args)>2:
    scene.name='01   Airframe'
    shader=(root.parents[1]/'crates/guns-render/src/shaders/hud-optics.wgsl').read_text()
    def coefficient(key):
        rgb=re.search(r'const '+key+r' = vec3f[(]([^)]+)[)]',shader).group(1)
        return tuple(map(float,rgb.split(',')))

    # This mesh represents both parallel faces in a single surface. A
    # refractive interface on its own displaces a second copy of the image.
    glass=bpy.data.objects['Pilot / hud_glass'].active_material
    nodes=glass.node_tree.nodes
    nodes.clear()
    output=nodes.new('ShaderNodeOutputMaterial')
    pane=nodes.new('ShaderNodeBsdfTransparent')
    pane.inputs[0].default_value=(*coefficient('COMBINER_PASS'),1)
    output.location.x=250
    glass.node_tree.links.new(pane.outputs[0],output.inputs['Surface'])
    for stem,title in [('1-cockpit','02   Level flight'),('2-turning','03   In the turn')]:
        projection(Path(args[2]).resolve(),stem,title,coefficient('PHOSPHOR'))
    if len(args)>3:
        for stem,title in [('dive','04   In the dive'),('climb','05   High angle of attack')]:
            projection(Path(args[3]).resolve(),stem,title,coefficient('PHOSPHOR'))

    if len(args)>4:
        for stem,title in [('1-coming','06   First pass'),('4-sight','07   Tracking the target')]:
            projection(Path(args[4]).resolve(),stem,title,coefficient('PHOSPHOR'))

        folder=Path(args[4]).resolve()
        if (folder/'look-down.hud').is_file():
            projection(folder,'look-down','08   Instrument check',coefficient('PHOSPHOR'))

for area in bpy.context.screen.areas:
    if area.type=='VIEW_3D':
        space=area.spaces.active
        space.region_3d.view_perspective='CAMERA'
        space.shading.color_type='TEXTURE'
        space.overlay.show_overlays=False
bpy.ops.object.select_all(action='DESELECT')
assert len([i for i in bpy.data.images if i.packed_file])>=4
print("Eagle:",len(shell),len(deck),eye)
bpy.ops.wm.save_as_mainfile(filepath=str(out),compress=True)
