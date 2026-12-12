import json,sys,urllib.request,time
B='http://127.0.0.1:7010'
def req(path, body=None, tok=None):
    h={'Content-Type':'application/json'}
    if tok: h['Authorization']='Bearer '+tok
    r=urllib.request.Request(B+path, data=json.dumps(body).encode(), headers=h, method='POST')
    try: return json.loads(urllib.request.urlopen(r).read() or b'null')
    except urllib.error.HTTPError as e: return {'HTTP':e.code,'body':e.read().decode()[:300]}
tok=req('/api/ui/session',{"capabilities":None})['token']
def snap():
    s=req('/api/ui/snapshot',{},tok)
    by={n['node_id']:n for n in s['nodes']}; return by
def find(by,*decls):
    cur=[n for n in by.values() if n['decl_id']=='scene'][0] if decls[0].startswith('ox') else [n for n in by.values() if n['node_type']=='oxipital_engine'][0]
    for d in decls:
        kids=cur.get('children',[])
        # fields can sit in a section folder (C# [Header])
        kids=kids+[g for c in kids if by[c]['decl_id'].startswith('oxs:') for g in by[c].get('children',[])]
        cur=next(by[c] for c in kids if by[c]['decl_id']==d)
    return cur
def val(n): return n['data']['param']['value']
def unity(path): return json.loads(urllib.request.urlopen('http://127.0.0.1:9020'+path).read())['VALUE'][0]
def setp(node,value): return req('/api/ui/intent',{"kind":"setParam","node":node['node_id'],"value":value,"behaviour":"Coalesce"},tok)
ok=lambda c,m: print(('PASS ' if c else 'FAIL ')+m)
LIFE=('oxn:Ballet','oxn:Orb_Groups','oxn:Orb_Group_1','oxn:FakeOrbGroup','oxp:life')
by=snap(); life=find(by,*LIFE)
print(setp(life,{"Float":42.5}))
time.sleep(0.5); ok(abs(unity('/Ballet/Orb_Groups/Orb_Group_1/FakeOrbGroup/life')-42.5)<1e-4, 'Golden -> Unity float')
rt=find(by,*LIFE[:-1],'oxp:renderType'); setp(rt,{"Enum":"UnlitAdditive"}); time.sleep(0.4)
ok(unity('/Ballet/Orb_Groups/Orb_Group_1/FakeOrbGroup/renderType')==1, 'Golden -> Unity enum: %s'%unity('/Ballet/Orb_Groups/Orb_Group_1/FakeOrbGroup/renderType'))
col=find(by,*LIFE[:-1],'oxp:color'); setp(col,{"Color":[0.0,2.0,0.5,1.0]}); time.sleep(0.4)
ok(unity('/Ballet/Orb_Groups/Orb_Group_1/FakeOrbGroup/color')==[0,2,0.5,1], 'Golden -> Unity HDR color')
import subprocess, os
def uset(*msgs): subprocess.run(['node',os.path.join(os.path.dirname(__file__),'unity_set.mjs'),json.dumps(list(msgs))],check=True)
G='/Ballet/Orb_Groups/Orb_Group_1/FakeOrbGroup'
uset({"COMMAND":"SET","DATA":{G+"/life":7.25, G+"/infiniteLife":1, G+"/emitterScale":[1,2,3]}}); time.sleep(0.5)
by=snap()
ok(val(find(by,*LIFE))=={"Float":7.25}, 'Unity -> Golden float %s'%val(find(by,*LIFE)))
ok(val(find(by,*LIFE[:-1],'oxp:infiniteLife'))=={"Bool":True}, 'Unity -> Golden bool')
ok(val(find(by,*LIFE[:-1],'oxp:emitterScale'))=={"Vec3":[1.0,2.0,3.0]}, 'Unity -> Golden vec3')
# trigger
reset=find(by,*LIFE[:-1],'oxp:ResetGroup'); r=setp(reset,{"Trigger":[]}); ok(r.get('success'),'trigger sent')
# add a group
N=int(unity('/Ballet/Orb_Groups/OrbManager/count'))+1; NG='oxn:Orb_Group_%d'%N
add=find(by,'oxn:Ballet','oxn:Orb_Groups','ox_add'); setp(add,{"Trigger":[]}); time.sleep(1.5)
by=snap()
try: g3=find(by,'oxn:Ballet','oxn:Orb_Groups',NG,'oxn:FakeOrbGroup','oxp:life'); ok(True,'ADD -> Orb Group %d mirrored, life=%s'%(N,val(g3)))
except StopIteration: ok(False,'ADD -> Orb Group %d mirrored'%N)
life_uuid=find(by,*LIFE)['uuid']
rem=find(by,'oxn:Ballet','oxn:Orb_Groups','ox_remove'); setp(rem,{"Trigger":[]}); time.sleep(1.5)
by=snap()
try: find(by,'oxn:Ballet','oxn:Orb_Groups',NG); ok(False,'REMOVE -> Orb Group %d gone'%N)
except StopIteration: ok(True,'REMOVE -> Orb Group %d gone'%N)
ok(find(by,*LIFE)['uuid']==life_uuid,'existing nodes keep their identity across structure changes')
# presets
eng=lambda by,f,p: find(by,f,f+'/'+p)
by=snap()
saved_life=unity(G+'/life'); setp(eng(by,'presets','new_name'),{"Str":"golden test"}); setp(eng(by,'presets','save'),{"Trigger":[]}); time.sleep(1)
by=snap()
opts=[o['variant_id'] for o in eng(by,'presets','preset')['data']['param'].get('constraints',{}).get('enum_options',[])]
ok('golden test' in opts,'preset saved and listed: %s'%opts)
ok('Saved' in val(eng(by,'presets','last'))['Str'],'last: %s'%val(eng(by,'presets','last')))
setp(find(by,*LIFE),{"Float":50.0}); time.sleep(0.3)
setp(eng(by,'presets','preset'),{"Enum":"golden test"}); setp(eng(by,'presets','time'),{"Float":1.0}); setp(eng(by,'presets','load'),{"Trigger":[]})
time.sleep(0.5); mid=unity(G+'/life')
time.sleep(1.2); end=val(snap()[find(by,*LIFE)['node_id']])['Float']
ok(saved_life<mid<50 and abs(end-saved_life)<1e-3,'preset load interpolates in Golden: mid %.2f end %.2f'%(mid,end))
setp(eng(by,'presets','delete'),{"Trigger":[]}); time.sleep(0.8)
by=snap(); opts=[o['variant_id'] for o in eng(by,'presets','preset')['data']['param'].get('constraints',{}).get('enum_options',[])]
ok('golden test' not in opts,'preset deleted, selection %s'%val(eng(by,'presets','preset')))
# gradient Unity -> Golden
uset({"COMMAND":"SET","DATA":{G+"/colorOverLife":{"mode":0,"colors":[[0,1,0,0],[1,0,0,1]],"alphas":[[0,1],[1,0]]}}}); time.sleep(2.2)
by=snap(); gr=find(by,*LIFE[:-1],'oxp:colorOverLife')
stops=[by[c] for c in gr['children'] if by[c]['node_type']=='gradient_stop']
desc=[[val(by[c]) for c in s['children']] for s in stops]
ok(len(stops)==2,'Unity gradient -> 2 Golden stops %s'%desc)
# gradient Golden -> Unity: change stop 2 color
s2=[s for s in stops if val(by[[c for c in s['children'] if by[c]['decl_id']=='position'][0]])['Float']>0.5][0]
c2=[by[c] for c in s2['children'] if by[c]['decl_id']=='color'][0]
setp(c2,{"Color":[0.0,1.0,0.0,0.5]}); time.sleep(0.6)
u=unity(G+'/colorOverLife'); ok(u['colors'][1][1:]==[0,1,0] and u['alphas'][1][1]==0.5,'Golden gradient edit -> Unity %s'%u)
