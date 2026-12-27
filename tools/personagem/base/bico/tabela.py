# where the hose leaves the nozzle, in the character's own space (x right, y up, z back), frame by frame: blender -b bico.blend --python tabela.py -- <anim dir> <out.rs>
import bpy,sys,os,json,struct,numpy as np
S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad/base/"; a=sys.argv[sys.argv.index('--')+1:]; os.environ['ANIM']=a[0]; sys.path.insert(0,S+'ombro'); import do_arquivo
arm=bpy.data.objects['esqueleto']; arm.data.pose_position='POSE'; q=json.load(open(S+'bico/ponta.json')); p=np.array(q['p']+[1]); d=np.array(q['d']); mw=np.array(arm.matrix_world); mi=np.linalg.inv(mw); n='mixamorig:RightHand'; out=[]
for f,nome in (('fuel','STANDING'),('walkfuel','WALKING')):
    k=struct.unpack_from('<I',open(a[0]+'/'+f+'.pma','rb').read(),4)[0]; l=[]
    for i in range(k-1):
        do_arquivo.pose(f,i); M=mw@np.array(arm.pose.bones[n].matrix@arm.data.bones[n].matrix_local.inverted())@mi; P=(M@p)[:3]; D=M[:3,:3]@d; g=lambda v:[-v[0],v[2],v[1]]; l.append(g(P)+g(D/np.linalg.norm(D)))
    print('Q',nome,k,np.array(l)[0].round(3),np.ptp(np.array(l),0).round(3)); out.append('const %s: [[f32; 6]; %d] = [\n'%(nome,k-1)+''.join('    ['+', '.join('%.3f'%x for x in r)+'],\n' for r in l)+'];\n')
open(a[1],'w').write(''.join(out))
