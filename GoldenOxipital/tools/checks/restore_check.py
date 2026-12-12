"""Golden is the master when Unity restarts: kill and restart the Live harness, Golden's values come back in Unity."""
import json, os, subprocess, sys, time, urllib.request
sys.path.insert(0, os.path.dirname(__file__))
B = 'http://127.0.0.1:7010'
HARNESS = sys.argv[1] if len(sys.argv) > 1 else "../../../../Oxipital-Packages/Live/Tests~/harness"
def req(path, body=None, tok=None):
    h = {'Content-Type': 'application/json'}
    if tok: h['Authorization'] = 'Bearer ' + tok
    r = urllib.request.Request(B + path, data=json.dumps(body).encode(), headers=h, method='POST')
    return json.loads(urllib.request.urlopen(r).read() or b'null')
tok = req('/api/ui/session', {"capabilities": None})['token']
def snap():
    return {n['node_id']: n for n in req('/api/ui/snapshot', {}, tok)['nodes']}
def find(by, *decls):
    cur = [n for n in by.values() if n['decl_id'] == 'scene'][0]
    for d in decls:
        kids = cur.get('children', [])
        # fields can sit in a section folder (C# [Header])
        kids = kids + [g for c in kids if by[c]['decl_id'].startswith('oxs:') for g in by[c].get('children', [])]
        cur = next(by[c] for c in kids if by[c]['decl_id'] == d)
    return cur
def setp(node, value): return req('/api/ui/intent', {"kind": "setParam", "node": node['node_id'], "value": value, "behaviour": "Coalesce"}, tok)
def unity(path): return json.loads(urllib.request.urlopen('http://127.0.0.1:9020' + path).read())['VALUE'][0]
def uset(*msgs): subprocess.run(['node', os.path.join(os.path.dirname(__file__), 'unity_set.mjs'), json.dumps(list(msgs))], check=True)
ok = lambda c, m: print(('PASS ' if c else 'FAIL ') + m)
G = ('oxn:Ballet', 'oxn:Orb_Groups')
def group(n): return '/Ballet/Orb_Groups/Orb_Group_%d/FakeOrbGroup' % n
def harness():
    return subprocess.Popen(['dotnet', 'bin/Debug/net8.0/harness.dll'], cwd=HARNESS, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

subprocess.run(['pkill', '-f', 'harness.dll'])
time.sleep(0.5); h = harness(); time.sleep(7)
by = snap()
count0 = unity('/Ballet/Orb_Groups/OrbManager/count')
setp(find(by, *G, 'ox_add'), {"Trigger": []}); time.sleep(2)
n = int(count0) + 1
by = snap()
setp(find(by, *G, 'oxn:Orb_Group_1', 'oxn:FakeOrbGroup', 'oxp:life'), {"Float": 42.5})
setp(find(by, *G, 'oxn:Orb_Group_%d' % n, 'oxn:FakeOrbGroup', 'oxp:life'), {"Float": 11.0})
setp(find(by, *G, 'oxn:Orb_Group_1', 'oxn:FakeOrbGroup', 'oxp:renderType'), {"Enum": "UnlitAdditive"})
time.sleep(0.6)
ok(unity(group(n) + '/life') == 11.0, 'before restart: Golden sets group %d life' % n)
life_uuid = find(by, *G, 'oxn:Orb_Group_%d' % n, 'oxn:FakeOrbGroup', 'oxp:life')['uuid']

# Unity restarts with its own defaults
h.terminate(); h.wait(); time.sleep(1.5)
h = harness(); time.sleep(8)
ok(unity('/Ballet/Orb_Groups/OrbManager/count') == n, 'after restart: Golden restored the group count %s' % unity('/Ballet/Orb_Groups/OrbManager/count'))
ok(abs(unity(group(1) + '/life') - 42.5) < 1e-4, 'after restart: group 1 life = Golden value %s' % unity(group(1) + '/life'))
ok(unity(group(1) + '/renderType') == 1, 'after restart: group 1 enum = Golden value %s' % unity(group(1) + '/renderType'))
ok(abs(unity(group(n) + '/life') - 11.0) < 1e-4, 'after restart: re-created group %d life = Golden value %s' % (n, unity(group(n) + '/life')))
by = snap()
ok(find(by, *G, 'oxn:Orb_Group_%d' % n, 'oxn:FakeOrbGroup', 'oxp:life')['uuid'] == life_uuid, 'Golden node of group %d kept its identity' % n)
# After the restore, Unity's own changes come back to Golden
uset({"COMMAND": "SET", "DATA": {group(1) + "/life": 7.25}}); time.sleep(0.8)
by = snap()
v = find(by, *G, 'oxn:Orb_Group_1', 'oxn:FakeOrbGroup', 'oxp:life')['data']['param']['value']
ok(v == {"Float": 7.25}, 'after restore: Unity -> Golden still live %s' % v)
h.terminate()
