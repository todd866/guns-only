"""Fit stride cycles and upper-body transitions from CMU Graphics Lab captures (120 Hz).

Supply the directory containing the MotionBuilder BVHs from the 2010
conversion. Values are body-relative angles in radians and distances in
metres scaled to the pilot's leg length. No original frames are shipped.
"""
import hashlib
import json
import sys
from math import sin,cos,sqrt,radians,atan2,acos,pi,dist
from pathlib import Path

def mul(a,b):
    return tuple(tuple(sum(x*y for x,y in zip(row,col)) for col in zip(*b)) for row in a)

def rotation(z,y,x):
    a,b,c=map(radians,(z,y,x))
    return mul(mul(((cos(a),-sin(a),0),(sin(a),cos(a),0),(0,0,1)),
                   ((cos(b),0,sin(b)),(0,1,0),(-sin(b),0,cos(b)))),
               ((1,0,0),(0,cos(c),-sin(c)),(0,sin(c),cos(c))))

def capture(path, rotations=None):
    lines=iter(Path(path).read_text().splitlines())
    stack=[]
    bones=[]
    for line in lines:
        words=line.split()
        if not words:continue
        if words[0]=='MOTION':break
        if words[0] in ('ROOT','JOINT','End'):
            name=words[1]
        elif words[0]=='{':stack.append(name)
        elif words[0]=='}':stack.pop()
        elif words[0]=='OFFSET':offset=tuple(map(float,words[1:]))
        elif words[0]=='CHANNELS':
            assert words[-3:]==['Zrotation','Yrotation','Xrotation']
            bones.append((stack[-1],stack[-2] if len(stack)>1 else None,offset))
    next(lines)
    assert abs(float(next(lines).split()[-1])-1/120)<1e-6
    next(lines) # calibration T pose
    frames=[]
    for line in lines:
        values=list(map(float,line.split()))
        if not values:continue
        pose,rot={},{}
        for i,(name,parent,offset) in enumerate(bones):
            turn=rotation(*values[3+3*i:6+3*i])
            if parent:
                rot[name]=mul(rot[parent],turn)
                pose[name]=tuple(p+sum(x*y for x,y in zip(row,offset)) for p,row in zip(pose[parent],rot[parent]))
            else:
                pose[name]=tuple(values[:3])
                rot[name]=turn
        if rotations is not None:rotations.append(rot)
        frames.append(pose)
    return frames

def sub(a,b):
    return tuple(x-y for x,y in zip(a,b))


def center(a,b):
    return tuple((x+y)/2 for x,y in zip(a,b))


# Lumped segment masses in kg for this character. The last column is the
# gear carried by that segment. Hip and neck helper nodes share the mass
# of their adjoining segment. This is a rig specification, not anatomy data.
def segments():
    yield "Hips", "LowerBack", 11, 2
    yield "LowerBack", "Spine", 8, 1
    yield "Spine", "Spine1", 10, 2
    yield "Spine1", "Neck", 7, 1
    yield "Neck", "Neck1", 1, 0
    yield "Neck1", "Head", 1, 0
    yield "Head", "Head", 5, 1.5
    for side in ("Left", "Right"):
        for a,b,mass,gear in [
            ("UpLeg","Leg",7.6,.25),("Leg","Foot",3.7,0),
            ("Foot","ToeBase",1.1,.65),("Shoulder","Arm",.35,0),
            ("Arm","ForeArm",2.05,0),("ForeArm","Hand",1.25,0),
            ("Hand","FingerBase",.45,.1)]:
            yield side+a,side+b,mass,gear


SEGMENTS=list(segments())


def mass_offset(pose,pelvis,scale,column):
    total=sum(row[column] for row in SEGMENTS)
    return [scale*sum(row[column]*((pose[row[0]][i]+pose[row[1]][i])*.5-pelvis[i])
                      for row in SEGMENTS)/total for i in range(3)]


def flex(a,b):
    return acos(max(-1,min(1,sum(x*y for x,y in zip(a,b))/
                              (dist(a,(0,0,0))*dist(b,(0,0,0))))))


def describe(pose,side,scale):
    other='Right' if side=='Left' else 'Left'
    sign=1 if side=='Left' else -1
    hip=pose[side+'UpLeg']
    ankle=pose[side+'Foot']
    toe=sub(pose[side+'ToeBase'],ankle)
    pelvis=center(hip,pose[other+'UpLeg'])
    hips=sub(hip,pose[other+'UpLeg'])
    shoulders=sub(pose[side+'Arm'],pose[other+'Arm'])
    spine=sub(center(pose[side+'Arm'],pose[other+'Arm']),pelvis)
    low=sub(pose['Spine'],pose['LowerBack'])
    high=sub(pose['Spine1'],pose['Spine'])
    neck=sub(pose['Head'],pose['Neck'])
    upper=sub(pose[side+'ForeArm'],pose[side+'Arm'])
    lower=sub(pose[side+'Hand'],pose[side+'ForeArm'])
    elbow=flex(upper,lower)
    thigh=sub(pose[side+'Leg'],hip)
    shin=sub(ankle,pose[side+'Leg'])
    body=mass_offset(pose,pelvis,scale,2)
    kit=mass_offset(pose,pelvis,scale,3)
    return dict(lowPitch=atan2(low[2],low[1]),lowRoll=atan2(-sign*low[0],low[1]),
                highPitch=atan2(high[2],high[1]),highRoll=atan2(-sign*high[0],high[1]),
                neckPitch=atan2(neck[2],neck[1]),neckRoll=atan2(-sign*neck[0],neck[1]),
                height=scale*pelvis[1],hipYaw=atan2(-hips[2],sign*hips[0]),
                hipRoll=atan2(hips[1],sign*hips[0]),chestYaw=atan2(-shoulders[2],sign*shoulders[0]),
                chestRoll=atan2(shoulders[1],sign*shoulders[0]),lean=atan2(spine[2],spine[1]),
                arm=atan2(-upper[2],-upper[1]),spread=atan2(sign*upper[0],-upper[1]),elbow=elbow,
                thigh=atan2(thigh[2],-thigh[1]),knee=flex(thigh,shin),
                track=scale*sign*(ankle[0]-hip[0]),
                forearm=atan2(sign*lower[0],sqrt(lower[2]**2+lower[1]**2)),
                bodyX=sign*body[0],bodyY=body[1],bodyZ=body[2],
                kitX=sign*kit[0],kitY=kit[1],kitZ=kit[2],
                lift=scale*ankle[1],reach=scale*(ankle[2]-pelvis[2]),pitch=atan2(-toe[1],toe[2]))


def checked_frames(path,digest):
    if hashlib.sha256(path.read_bytes()).hexdigest()!=digest:
        raise ValueError(f"Different capture or BVH conversion: {path}")
    return capture(path)


def turn_samples(path,digest,start,side):
    """Shoulder line relative to the hip line, positive into either turn."""
    sign=1 if side=='Left' else -1
    for pose in checked_frames(path,digest)[start:]:
        def line(name):
            x,_,z=sub(pose['Left'+name],pose['Right'+name])
            return sign*atan2(-z,x)
        hip=line('UpLeg')
        twist=line('Arm')-hip
        yield hip,atan2(sin(twist),cos(twist))
        if hip>radians(85):
            break


def turn_modes(path,digest,start,side):
    # Fit two sine modes with zero twist at both ends. Turn samples are
    # unevenly spaced in angle, so the two columns are not orthogonal.
    a=b=c=d=e=0
    for hip,twist in turn_samples(path,digest,start,side):
        angle=max(0,min(pi,2*hip))
        p,q=sin(angle),sin(2*angle)
        a+=p*p
        b+=p*q
        c+=q*q
        d+=p*twist
        e+=q*twist
    return (d*c-b*e)/(a*c-b*b),(e*a-b*d)/(a*c-b*b)


def turn_reference(source):
    # Unseen trials. Bin the measured shoulder twist by pelvis bearing.
    rows=[]
    for name,digest,start,side in [
        ('16_42','e1de6e778d55ecf82248170686aeb16796bbfd0edc4a8473e10496e520bdd440',42,'Left'),
        ('16_44','89425de9c4c743352428c528be2c1b50a93fe0634cf08fce6de81233daa40955',54,'Right')]:
        samples=list(turn_samples(source/(name+'.bvh'),digest,start,side))
        row=[]
        for bearing in range(15,90,15):
            values=[y for x,y in samples if abs(x-radians(bearing))<radians(7.5)]
            row.append(round(sum(values)/len(values),6))
        rows.append(row)
    return rows


def arm_path(path,digest,start,end,side,intervals):
    """Order by the leading hand for stops, inside hand for turns."""
    frames=checked_frames(path,digest)
    order=[side,'Right' if side=='Left' else 'Left']
    result=[]
    for i in range(intervals+1):
        pose=frames[round(start+(end-start)*i/intervals)]
        # Strip out translation and the shoulder line's changing azimuth.
        x,_,z=sub(pose['LeftArm'],pose['RightArm'])
        yaw=atan2(-z,x)
        local={name:(x*cos(yaw)-z*sin(yaw),y,z*cos(yaw)+x*sin(yaw))
               for name,(x,y,z) in pose.items()}
        pair=[describe(local,hand,1) for hand in order]
        result.append([arm[key] for arm in pair for key in ('arm','spread','elbow')])
    return result


def paired(a,b):
    return [[round((x+y)/2,5) for x,y in zip(left,right)] for left,right in zip(a,b)]


def foot_travel(path,digest,contacts):
    """Forward travel in world space from opposite strike to same-side strike."""
    frames=checked_frames(path,digest)
    result=[]
    for start,end,side in contacts:
        def ankle(k):
            frame=start+(end-start)*(.5+.05*k)
            i=int(frame)
            z=frames[i][side+'Foot'][2]
            return z+(frame-i)*(frames[min(i+1,end)][side+'Foot'][2]-z)
        origin=ankle(0)
        length=ankle(10)-origin
        result.append([(ankle(k)-origin)/length for k in range(11)])
    curve=[round(sum(samples)/len(samples),6) for samples in zip(*result)]
    assert all(b>a for a,b in zip(curve,curve[1:]))
    return curve


def fit(path,digest,contacts,paths=None):
    frames=checked_frames(path,digest)
    first=frames[0]
    scale=.85/sum(dist(first['Left'+a],first['Left'+b]) for a,b in [('UpLeg','Leg'),('Leg','Foot')])
    if paths is not None:
        # Remove the straight path between matching contacts before mirroring.
        # Reflect capture X to match the pilot's left side at negative X.
        lateral={}
        for start,end,side in contacts:
            sign=-1 if side=='Left' else 1
            for key,bone in [('pelvis','UpLeg'),('shoulders','Arm')]:
                x=[center(p['Left'+bone],p['Right'+bone])[0] for p in frames[start:end+1]]
                for i,value in enumerate(x[:-1]):
                    u=i/(end-start)
                    residual=value-x[0]-u*(x[-1]-x[0])
                    lateral.setdefault(key,[]).append((u,sign*scale*residual))
                # Fore-aft travel repeats twice per stride. Detrend the
                # forward component but keep its sign for either foot.
                z=[center(p['Left'+bone],p['Right'+bone])[2] for p in frames[start:end+1]]
                for i,value in enumerate(z[:-1]):
                    u=i/(end-start)
                    residual=value-z[0]-u*(z[-1]-z[0])
                    lateral.setdefault(key+'Forward',[]).append((u,scale*residual))
        paths.append(harmonics(lateral))
    tracks={}
    for start,end,side in contacts:
        for i in range(start,end):
            for key,value in describe(frames[i],side,scale).items():
                tracks.setdefault(key,[]).append(((i-start)/(end-start),value))
    return harmonics(tracks)


def harmonics(tracks):
    result={}
    for key,series in tracks.items():
        avg=sum(x for t,x in series)/len(series)
        base=avg
        if key in ('height','bodyY','kitY'):base=0
        if key=='lift':base=avg-min(x for t,x in series)
        weights=[base]
        for k in range(1,7):
            for f in [cos,sin]:
                weights.append(2*sum((x-avg)*f(2*pi*k*t) for t,x in series)/len(series))
        result[key]=[round(x,6) for x in weights]
    return result


def signature(frames,rotations,start,end):
    """Full 31-node teacher. Translation in metres relative to hip midpoint,
    two world-space rotation axes and their time derivatives at each joint.
    The final axis is the cross product. No Euler wrap at +/- pi.
    """
    first=frames[start]
    scale=.85/sum(dist(first['Left'+a],first['Left'+b]) for a,b in [('UpLeg','Leg'),('Leg','Foot')])
    def sample(i):
        pose=frames[i]
        center_hip=center(pose['LeftUpLeg'],pose['RightUpLeg'])
        state={}
        for name,point in pose.items():
            xyz=[scale*x for x in sub(point,center_hip)]
            state[name]=xyz+[r[j] for j in (0,1) for r in rotations[i][name]]
        return state
    tracks={}
    prev,now=sample(start-1),sample(start)
    for i in range(start,end):
        nxt=sample(i+1)
        for name,q in now.items():
            velocity=[60*(b-a) for a,b in zip(prev[name],nxt[name])]
            for j,x in enumerate(q+velocity):
                tracks.setdefault((name,j),[]).append(((i-start)/(end-start),x))
        prev,now=now,nxt
    return tracks


def survey(source):
    """Fit one complete left-contact cycle. Score a different cycle when
    available. The short jog is explicitly a reconstruction check only."""
    result={}
    for mode,file,training,check in [
        ('walk','16_15.bvh',(134,273),(273,412)),
        ('jog','16_35.bvh',(4,100),(4,100))]:
        rotations=[]
        poses=capture(source/file,rotations)
        train=signature(poses,rotations,*training)
        evaluation=signature(poses,rotations,*check)
        coefficients=harmonics(train)
        errors={}
        for (name,j),series in evaluation.items():
            sums=errors.setdefault(name,[0.,0.,0.,0.])
            weights=coefficients[name,j]
            for t,value in series:
                fit=weights[0]+sum(weights[2*k-1]*cos(2*pi*k*t)+weights[2*k]*sin(2*pi*k*t)
                                   for k in range(1,7))
                sums[2*(j>=9)+(j%9>=3)]+=(fit-value)**2/len(series)
        result[mode]=dict(dimensions=len(train),held_out=training!=check,
            columns=['position_m','orientation_axes','velocity_m_per_s','axis_rate_per_s'],
            rms={name:[round(sqrt(x),6) for x in row] for name,row in errors.items()})
    return result


# Align the runners at foot contact. Each person has one vote regardless
# of how many complete steps were recorded. The game still controls step timing.
ARM_CHANNELS=('arm','spread','elbow','forearm')
def arm_residuals(path,digest,cycles):
    """Half the difference between the two arms at equivalent foot contacts.

    Use simultaneous observations so one-sided gestures cannot leak into
    the opposite hand. A half cycle changes the sign of odd harmonics.
    Keep the mean and first two harmonics of each residual.
    """
    frames=checked_frames(path,digest)
    out=[]
    for start,end in cycles:
        tracks=[]
        for side in ('Left','Right'):
            data={key:[] for key in ARM_CHANNELS}
            for i in range(start,end):
                values=describe(frames[i],side,1)
                for key in data:
                    data[key].append(((i-start)/(end-start),values[key]))
            tracks.append(harmonics(data))
        out.append({key:[round(.5*(a-sign*b),6)
                         for a,b,sign in zip(tracks[0][key],tracks[1][key],(1,-1,-1,1,1))]
                    for key in ARM_CHANNELS})
    return out


def slow_fit(source,walk):
    # Mirrored cycles three frames after peak forward ankle reach.
    # Give each walker equal influence on timing regardless of arm span
    # or swing amplitude. Keep the pilot's usual excursion before applying
    # speed and equipment constraints in the rig.
    trials=[
        fit(source/'07_04.bvh','320fceb9f8269b8d44f5142385e98e236eccc24cee3728d8227a4933abb82564',
            [(49,228,'Left'),(228,399,'Left'),(141,315,'Right')]),
        fit(source/'08_04.bvh','1acf07634f97a864cb764f4adf22e5ef950ccff32748ea2f62b772bd81010176',
            [(36,195,'Left'),(195,353,'Left'),(117,273,'Right'),(273,432,'Right')])]
    def norm(row):
        return sqrt(sum(x*x for x in row))
    slow={}
    for key in ('hipYaw','chestYaw','arm','elbow'):
        rows=[trial[key][1:7] for trial in trials]
        pooled=[sum(x/norm(row) for x,row in zip(pair,rows)) for pair in zip(*rows)]
        gain=norm(walk[key][1:])/norm(pooled)
        slow[key]=[walk[key][0]]+[round(x*gain,6) for x in pooled]
    return slow


def running_fit(source,jog,paths):
    sets=[
        jog,
        fit(source/'35_18.bvh','e0a8b366b4cf33b6b97668541f5c8c6bbcaa9a99e14472e195c0939611737989',
            [(29,122,'Left'),(75,169,'Right')],paths),
        fit(source/'09_04.bvh','9fd8f872739053df52ecd1b26f499ee74520837062cd5bedfad2cfdfbe7cdc40',
            [(42,131,'Right')],paths)]
    return {key:[round(sum(row)/len(sets),6) for row in zip(*(s[key] for s in sets))]
            for key in jog}


def wrist_spread(links):
    """Angular standard deviations in degrees, relative to the elbow plane."""
    from math import asin,degrees,hypot
    from statistics import pstdev

    def unit(v):
        length=hypot(*v)
        return [x/length for x in v]

    def cross(a,b):
        return [a[i-2]*b[i-1]-a[i-1]*b[i-2] for i in range(3)]

    rows=[]
    for upper,lower,hand in links:
        fore=unit(lower)
        across=unit(cross(fore,upper))
        along=cross(fore,across)
        axis=unit(hand)
        rows.append([degrees(asin(max(-1,min(1,sum(x*y for x,y in zip(axis,basis))))))
                     for basis in (across,along)])
    return [round(pstdev(col),2) for col in zip(*rows)]


def check_sway(source,packed):
    import subprocess
    sampler=Path(__file__).resolve().parents[1]/'apps/spellrun/test/sample-run.mjs'
    samples=json.loads(subprocess.check_output(['node',sampler,packed]))
    for name,sha,start,end in [
        ('02_03','6f4d38b92b041221030de2e1058903e0f7a8fa08f9c6c9efabf7df9a128011ac',52,148),
        ('35_21','9aabc697ac14fcde28212d5c79de1ece6cba6a9896aabb0b1cde97b350554b2d',32,118)]:
        frames=checked_frames(source/(name+'.bvh'),sha)[start:end+1]
        first=frames[0]
        scale=.85/sum(dist(first['Left'+a],first['Left'+b]) for a,b in [('UpLeg','Leg'),('Leg','Foot')])
        errors={}
        for key,bone in [('hip','UpLeg'),('shoulder','Arm'),('head','Head')]:
            points=[p['Head'] if bone=='Head' else center(p['Left'+bone],p['Right'+bone]) for p in frames]
            for axis,suffix in enumerate(('', 'Vertical', 'Forward')):
                # Mirror lateral position only. Compare oscillations about
                # each rig's own mean height and forward offset.
                x=[(-scale if axis==0 else scale)*p[axis] for p in points]
                path=[value-(x[-1]-x[0])*i/(end-start) for i,value in enumerate(x)]
                mean=sum(path[:-1])/(end-start)
                origin=sum(s[key][axis] for s in samples)/len(samples) if axis else 0
                total=0
                for sample in samples:
                    u=sample['phase']%1*(end-start)
                    i=int(u)
                    target=path[i]+(u-i)*(path[i+1]-path[i])-mean
                    total+=(sample[key][axis]-origin-target)**2
                errors[key+suffix]=round(1000*sqrt(total/len(samples)),2)
        # Use one complete left stride per held-out trial. Reflect X
        # for the rig and resize each segment to the pilot independently.
        def link(a,b,length):
            return [(y-x)*length*sign/dist(a,b) for x,y,sign in zip(a,b,(-1,1,1))]
        for j,side in enumerate(('Left','Right')):
            path=[]
            # Compare forward placement without subtracting the mean.
            # Retarget the spine and half shoulder width separately so
            # different builds do not bias the measured arm excursion.
            depth=[]
            for frame in frames:
                a,b,c=[frame[side+k] for k in ('Arm','ForeArm','Hand')]
                elbow=link(a,b,.292)
                wrist=[x+y for x,y in zip(elbow,link(b,c,.291))]
                path.append((elbow,wrist))
                pelvis=center(frame['LeftUpLeg'],frame['RightUpLeg'])
                chest=center(frame['LeftArm'],frame['RightArm'])
                origin=link(pelvis,chest,.441)[2]+link(chest,a,.215)[2]
                depth.append((origin,origin+elbow[2],origin+wrist[2]))
            for k,key in enumerate(('Shoulder','Elbow','Wrist')):
                total=0
                for sample in samples:
                    u=sample['phase']%1*(end-start)
                    i=int(u)
                    expected=depth[i][k]+(u-i)*(depth[i+1][k]-depth[i][k])
                    actual=sample['shoulderDepth'][j]+(sample['arms'][j][k-1][2] if k else 0)
                    total+=(actual-expected)**2
                errors[side+key+'FromHipForward']=round(1000*sqrt(total/len(samples)),2)
            for k,key in enumerate(('Elbow','Wrist')):
                total=lateral=0
                for sample in samples:
                    u=sample['phase']%1*(end-start)
                    i=int(u)
                    expected=[x+(u-i)*(y-x) for x,y in zip(path[i][k],path[i+1][k])]
                    actual=sample['arms'][j][k]
                    total+=dist(actual,expected)**2
                    lateral+=(actual[0]-expected[0])**2
                errors[side+key]=round(1000*sqrt(total/len(samples)),2)
                errors[side+key+'Lateral']=round(1000*sqrt(lateral/len(samples)),2)
        # FingerBase shares the wrist origin in these BVHs. Use the
        # first index joint as a proxy for the long axis of the hand.
        # Compare variation only, as its resting direction differs by side.
        spread={}
        for j,side in enumerate(('Left','Right')):
            recorded=[]
            for frame in frames[:-1]:
                a,b,c,d=[frame[side+k] for k in ('Arm','ForeArm','Hand','HandIndex1')]
                recorded.append((sub(b,a),sub(c,b),sub(d,c)))
            rig=[]
            for sample in samples:
                elbow,wrist=sample['arms'][j]
                rig.append((elbow,sub(wrist,elbow),sample['palms'][j]))
            spread[side]=dict(capture=wrist_spread(recorded),pilot=wrist_spread(rig))
        print(json.dumps(dict(trial=name,rms_mm=errors,wrist_sd_deg=spread)))


def comparison_runs():
    return [
        ('35_21','9aabc697ac14fcde28212d5c79de1ece6cba6a9896aabb0b1cde97b350554b2d',[(32,118,'Left')]),
        ('02_03','6f4d38b92b041221030de2e1058903e0f7a8fa08f9c6c9efabf7df9a128011ac',
         [(52,148,'Left'),(7,100,'Right')])]


def boot_reference(source):
    # Measure toe-down rotation relative to each foot's flattest early
    # stance. This cancels the slope from ankle to toe in the BVH rig.
    rows=[]
    for name,sha,contacts in comparison_runs():
        frames=checked_frames(source/(name+'.bvh'),sha)
        for start,end,side in contacts:
            values=[describe(pose,side,1)['pitch'] for pose in frames[start:end]]
            flat=min(values[:len(values)//5])
            row=[]
            for k in range(8,16):
                index=k*len(values)/20
                i=int(index)
                row.append(round(values[i]+(index-i)*(values[i+1]-values[i])-flat,6))
            rows.append(row)
    return rows


def check_fit(source,baseline,pooled,channels):
    # Both a new trial by a familiar runner and an entirely unseen runner.
    for name,sha,contacts in comparison_runs():
        target=fit(source/(name+'.bvh'),sha,contacts)
        # Orthogonality turns mean square error over one cycle into a
        # weighted sum of squared coefficient differences.
        def score(model):
            return {key:round(sqrt(sum((a-b)**2*(.5 if i else 1)
                for i,(a,b) in enumerate(zip(model[key],target[key])))),5)
                for key in channels}
        print(json.dumps(dict(trial=name,one=score(baseline),three=score(pooled))))


if __name__=='__main__':
    source=Path(sys.argv[1])
    if sys.argv[2:3]==['--check-sway']:
        check_sway(source,sys.argv[3])
        sys.exit(0)
    if sys.argv[2:]==['--boot-reference']:
        print('// CMU 35_21 left, 02_03 left and right, generated by tools/fit-stride.py --boot-reference')
        print('export const bootReference='+json.dumps(boot_reference(source),separators=(',',':'))+';')
        sys.exit(0)
    if sys.argv[2:]==['--turn-reference']:
        print('// CMU 16_42 and 16_44, generated by tools/fit-stride.py --turn-reference')
        print('export const turnReference='+json.dumps(turn_reference(source),separators=(',',':'))+';')
        sys.exit(0)
    if sys.argv[2:]==['--slow-reference']:
        # Keep the comparison walker out of the runtime coefficients.
        comparison=(source/'37_01.bvh','9103f9659627e54efd5cdc032185de5262571e9382ad5103da53d2d110ffe604',
                   [(161,317,'Left'),(317,470,'Left'),(80,238,'Right'),(238,391,'Right')])
        target=fit(*comparison)
        print('// CMU 37_01, generated by tools/fit-stride.py --slow-reference')
        print('export const travelReference='+json.dumps(foot_travel(*comparison),separators=(',',':'))+';')
        print('export const slowReference={')
        for key in ('hipYaw','chestYaw','arm','elbow'):
            print('  '+key+':'+json.dumps(target[key][1:],separators=(',',':'))+',')
        print('};')
        sys.exit(0)
    if sys.argv[2:]==['--survey']:
        print(json.dumps(survey(source),indent=2))
        sys.exit(0)
    # Heel contacts, zero based, after calibration. Average mirrored cycles.
    walk_source=(source/'16_15.bvh','7459cd4be169477b4e2c629075a9cde9436e37a87cdf4e774574400f4ec942d8')
    contacts=[(134,273,'Left'),(273,412,'Left'),(65,203,'Right'),(203,342,'Right')]
    walk=fit(*walk_source,contacts)
    jog_source=(source/'16_35.bvh','d20d54a9ccebd7aaf4aa6c4d7662c4905d47009401895de216a914edecf287be')
    paths=[]
    jog=fit(*jog_source,
            [(4,100,'Left'),(52,148,'Right')],paths)
    pooled=running_fit(source,jog,paths)
    # Opposite contacts have opposite offsets. Retain the two lowest odd modes.
    sway={key:[round(sum(row[key][i] for row in paths)/len(paths),6) for i in (1,2,5,6)]
          for key in ('pelvis','shoulders')}
    for key in ('pelvisForward','shouldersForward'):
        sway[key]=[round(sum(row[key][i] for row in paths)/len(paths),6) for i in (3,4,7,8)]
    if sys.argv[2:] in (['--check-arms'],['--check-run']):
        check_fit(source,jog,pooled,ARM_CHANNELS if sys.argv[2]=='--check-arms' else jog)
        sys.exit(0)
    jog.update(pooled)
    slow=slow_fit(source,walk)
    # Stops use 100 ms samples. Align the last forward swing before braking.
    stops=paired(
        arm_path(source/'16_08.bvh','63cf40ddd89cbe348d8a155d40ed4c1a8b77947a6e57b12bc07dcf556a3b2ed0',86,230,'Left',12),
        arm_path(source/'16_57.bvh','b400e99a6acc63ccf04434a678c82673ad58f93f87bdaac87303c2dc2f775afc',66,210,'Right',12))
    # Turns use progress through the change of direction, mirrored by side.
    left_turn=(source/'16_41.bvh','4a41df6f5c06ae6c5562f8d427c01cb6b73ccc6a6c4afcfe96750a18eb356bf8',42,'Left')
    right_turn=(source/'16_43.bvh','dd4efb8fe3df03f5a8b76a4d7b78e1f6ddc017dabe63c18d879032450b171fae',54,'Right')
    turns=paired(arm_path(*left_turn[:3],114,left_turn[3],8),arm_path(*right_turn[:3],174,right_turn[3],8))
    steering=[round((a+b)/2,6) for a,b in zip(turn_modes(*left_turn),turn_modes(*right_turn))]
    print('// Generated by tools/fit-stride.py from CMU Graphics Lab subjects 7, 8, 9, 16 and 35.')
    print('export const footTravel='+json.dumps(foot_travel(*walk_source,contacts),separators=(',',':'))+';')
    # Follow one performer's handedness across the speed change.
    first,second=arm_residuals(*walk_source,[(134,273),(273,412)])
    running,=arm_residuals(*jog_source,[(4,100)])
    for name,tracks in [('walk',walk),('slowWalk',slow),('runSway',sway),('jog',jog),('walkA',first),('walkB',second),('runBias',running)]:
        print('export const '+name+'={')
        for key,values in tracks.items():
            print('  '+key+':'+json.dumps(values,separators=(',',':'))+',')
        print('};')

    for name,tracks in [('braking',stops),('cornering',turns)]:
        print('export const '+name+'=[')
        for row in tracks:
            print('  '+json.dumps(row,separators=(',',':'))+',')
        print('];')
    print('export const turnTwist='+json.dumps(steering,separators=(',',':'))+';')
