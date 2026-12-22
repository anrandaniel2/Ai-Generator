import json,urllib.request,urllib.parse,gzip,time,collections
def get(u,data=None,raw=False):
    try:
        r=urllib.request.Request(u,data=data,headers={"User-Agent":"Mozilla/5.0","Accept":"*/*","Content-Type":"application/json"})
        with urllib.request.urlopen(r,timeout=25) as f:
            b=f.read()
            if b[:2]==b"\x1f\x8b": b=gzip.decompress(b)
            return f.status,(b if raw else b.decode("utf8","replace"))
    except urllib.error.HTTPError as e:
        return e.code,e.read()[:200].decode("utf8","replace")
    except Exception as e: return 0,str(e)
def deliver(i):
    s,b=get(f"https://assetdelivery.roblox.com/v1/asset?id={i}",raw=True)
    if s!=200: return s,None
    return s,b
for u in ["https://apis.roblox.com/toolbox-service/v1/items/details?assetIds=17189810812%2C93567467335826",
 "https://apis.roblox.com/toolbox-service/v1/items/details?assetIds=93567467335826",
 "https://apis.roblox.com/toolbox-service/v1/items/details?assetIds=507777826",
 "https://economy.roblox.com/v2/assets/17189810812/details","https://economy.roblox.com/v2/assets/507777826/details",
 "https://develop.roblox.com/v1/assets?assetIds=17189810812,507777826",
 "https://apis.roblox.com/toolbox-service/v2/assets:search?searchCategoryType=Model&query=classroom&maxPageSize=3",
 "https://apis.roblox.com/toolbox-service/v2/assets:search?searchCategoryType=Animation&query=walk&maxPageSize=3",
 "https://apis.roblox.com/toolbox-service/v1/marketplace/24?keyword=walk&limit=30&includeOnlyVerifiedCreators=false",
 "https://catalog.roblox.com/v1/search/items/details?Category=12&Subcategory=39&Limit=10&Keyword=dance",
 "https://catalog.roblox.com/v1/search/items?category=AvatarAnimations&limit=10",
 "https://avatar.roblox.com/v2/avatar/users/1/avatar"]:
    s,b=get(u); print("==",s,u); print(b[:900])
print("## animation availability")
seen=collections.OrderedDict()
for kw in ["walk","run","sit","idle","laugh","dance","wave","cry","point","talk","scared","punch","r6 walk","fall"]:
    s,b=get(f"https://apis.roblox.com/toolbox-service/v1/marketplace/24?keyword={urllib.parse.quote(kw)}&limit=30")
    try: ids=[x["id"] for x in json.loads(b)["data"]]
    except Exception: print(kw,s,b[:100]); continue
    ok=[]
    for i in ids[:14]:
        s,d=deliver(i); 
        if d: ok.append((i,len(d),d[:24]))
    print(kw,len(ids),"downloadable:",ok[:6], len(ok))
print("## classroom models")
for kw in ["classroom","school classroom","school desk","school hallway","playground","cafeteria"]:
    s,b=get(f"https://apis.roblox.com/toolbox-service/v1/marketplace/10?keyword={urllib.parse.quote(kw)}&limit=30")
    ids=[x["id"] for x in json.loads(b)["data"]]
    ok=[]
    for i in ids[:20]:
        s,d=deliver(i)
        if d: ok.append((i,len(d)))
    print(kw,len(ids),ok)
print("## known roblox animations")
for i in [507777826,507767714,507766388,507766666,2506281703,507770818,507770677,507771019,507770239,507770453,507770718,507765000,507767968,507765644,180426354,180435571,178130996,125750702,180436334,180436148,182393478,128777973,128853357,129423131,129423030,129967390,182435998,3489171152,3489173414,3344650532,3333432454,4841399916,4841405708,5915712534,5917570207,5937558680]:
    s,d=deliver(i); print(i,s,len(d) if d else None,(d or b"")[:16])
print("## avatars")
for uid in [1,156,2,3,261,1000,8,13,20,21,25,48103520]:
    s,b=get(f"https://avatar.roblox.com/v2/avatar/users/{uid}/avatar")
    if s!=200: print(uid,s,b[:80]); continue
    j=json.loads(b); r=[]
    for a in j["assets"]:
        s,d=deliver(a["id"]); r.append((a["id"],a["assetType"]["name"],s))
    print(uid,j["playerAvatarType"],r)
