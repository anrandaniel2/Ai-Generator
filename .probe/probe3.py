import json,urllib.request,urllib.parse,urllib.error,re,time
UA={'User-Agent':'Roblox/WinInet'}
def get(u,h={}):
    for a in range(4):
        try:
            r=urllib.request.urlopen(urllib.request.Request(u,headers={**UA,**h}),timeout=30); return r.status,r.read()
        except urllib.error.HTTPError as e:
            if e.code==429: time.sleep(6*(a+1)); continue
            return e.code,e.read()
        except Exception as e: return 0,str(e).encode()
    return 429,b''
def dl(i): return get(f'https://assetdelivery.roblox.com/v1/asset?id={i}')
def kind(b):
    return ('KFS' if b'KeyframeSequence' in b else '')+('CURVE' if b'CurveAnimation' in b else '')+(' UTorso' if b'UpperTorso' in b else '')+(' Torso' if b'Torso' in b.replace(b'UpperTorso',b'').replace(b'LowerTorso',b'') else '')+f' {len(b)} {b[:8]!r}'
print('## emotes')
cur='';n=0
while n<4:
    s,b=get('https://catalog.roblox.com/v1/search/items/details?Category=12&Subcategory=39&Limit=30&CreatorTargetId=1&CreatorType=1'+(f'&Cursor={urllib.parse.quote(cur)}' if cur else ''))
    if s!=200: print(s,b[:200]); break
    j=json.loads(b)
    for d in j['data']:
        s,e=dl(d['id']); inner=re.findall(rb'(?:rbxassetid://|asset/?\?id=)(\d+)',e)
        r=''
        if inner:
            s2,k=dl(int(inner[0])); r=f'{inner[0].decode()} {s2} {kind(k) if s2==200 else ""}'
        print(d['id'],d['name'],'->',s,r)
    cur=j.get('nextPageCursor'); n+=1
    if not cur: break
print('## anim packs')
s,b=get('https://catalog.roblox.com/v1/search/items/details?Category=12&Subcategory=38&Limit=30')
print(s, b[:200] if s!=200 else [(d['id'],d.get('itemType'),d['name'],d.get('creatorName')) for d in json.loads(b)['data']])
for bid in (667,82,80,56,68,33,39,43,48,63,75,79,81,83,356):
    s,b=get(f'https://catalog.roblox.com/v1/bundles/{bid}/details')
    if s==200:
        j=json.loads(b); print(bid,j['name'],j['creator']['name'],[(i['id'],i['name']) for i in j['items'] if i['type']=='Asset'][:9])
print('## classic ids')
for i in (178130996,180426354,180436148,180436334,180435792,180435571,182393478,182436842,182436935,182435998,128777973,128853357,129423030,129423131,129967390,129967478,125750544,125750618,125750702,125750759,125750800,125750867,507765951,507766951,507767968,507768375,507768133,507770453,507770677,522635514,522638767,2506281703,913376220,913402848,913384386,913389285,616006778,616008087,616010382,616013216,616008936,616003713,616005863,656117400,656118341,656121766,656118852,782841498,782845736,1083195517,1083214717,1083216690,1083178339,750781874,750782770,750785693,742637544,742638445,742640026,845397899,845400520,845403856,845386501,891621366,891633237,891636393,910004836,910009958,910025107,910034870,10921259953,10921261968,10921269718,10921262864,10921248039,10921255446,10921244891):
    s,b=dl(i); print(i,s,kind(b) if s==200 else '')
print('## wearables')
for q in ('Category=3&Subcategory=56','Category=3&Subcategory=57','Category=4&Subcategory=20','Category=3&Subcategory=12','Category=3&Subcategory=14','Category=11','Category=4&Subcategory=10'):
    s,b=get(f'https://catalog.roblox.com/v1/search/items/details?{q}&Limit=30&CreatorTargetId=1&CreatorType=1&MaxPrice=0')
    print('#',q,s, b[:150] if s!=200 else '')
    if s!=200: continue
    for d in json.loads(b)['data']:
        if d['itemType']!='Asset': print('  bundle',d['id'],d['name'],[(x['id'],x['name']) for x in d.get('bundledItems',[])][:8]); continue
        s,e=dl(d['id']); t=''
        m=re.findall(rb'(?:rbxassetid://|asset/?\?id=)(\d+)',e)
        if m: t=str([(int(x),dl(int(x))[0]) for x in dict.fromkeys(m[:3])])
        print('  ',d['id'],d.get('assetType'),d['name'],d.get('price'),s,t)
print('## audio')
s,b=get('https://apis.roblox.com/toolbox-service/v1/marketplace/3?limit=20&keyword=school%20bell&creatorTargetId=1&creatorType=1&includeOnlyVerifiedCreators=false')
print(s,b[:300])
for kw in ('school bell','laugh','ambient','sad piano'):
    s,b=get('https://apis.roblox.com/toolbox-service/v1/marketplace/3?limit=5&includeOnlyVerifiedCreators=false&keyword='+urllib.parse.quote(kw))
    try:
        for d in json.loads(b)['data']: print(kw,d['id'],dl(d['id'])[0])
    except Exception as e: print(s,b[:100])
for i in (1837879082,9042666762,1843463175,1846575559,9112854440,9120386436): print('snd',i,dl(i)[0])
