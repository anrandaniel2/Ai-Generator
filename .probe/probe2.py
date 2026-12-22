import re
exec(open('.probe/probe.py').read().split("for u in [")[0])
T=re.findall(r"\((\d+), (\d+), \"([^\"]+)\"",open('.probe/templates.txt').read())
print("## templates")
for u,p,n in T:
    s,d=deliver(int(p)); print(p,n,s,len(d) if d else None)
print("## NIM")
s,b=get("https://integrate.api.nvidia.com/v1/models")
for m in json.loads(b)["data"]:
    print(m["id"],"TOOLS" if m.get("supports_tools") else "",end="; ")
print("\n## roblox emotes/anims")
cur="";n=0;ids=[]
for sub in (39,38):
  cur=""
  for page in range(6):
    s,b=get(f"https://catalog.roblox.com/v1/search/items/details?Category=12&Subcategory={sub}&Limit=30&CreatorTargetId=1&CreatorType=User&IncludeNotForSale=true&cursor={cur}")
    try:j=json.loads(b)
    except Exception: print(s,b[:200]);break
    if "data" not in j: print(s,b[:200]);break
    for x in j["data"]: ids.append((x["id"],x["itemType"],x.get("assetType"),x["name"],x.get("price")))
    cur=j.get("nextPageCursor") or ""
    if not cur: break
    time.sleep(1.5)
print(len(ids))
for x in ids:
    extra=""
    if x[1]=="Asset":
        s,d=deliver(x[0]); m=re.findall(rb"(?:rbxassetid://|asset/\?id=|\?id=)(\d+)",d or b""); extra=f"{s} {[int(i) for i in m][:4]}"
    print(x,extra)
print("## names")
for i in [507777826,507767714,507766388,2506281703,507770818,507770677,507771019,507770239,507770453,180426354,180435571,178130996,125750702,180436334,180436148,182393478,128777973,128853357,129423131,129423030,129967390,182435998,522635514,522638767,913376220,913402848,913384386,913389285]:
    s,b=get(f"https://economy.roblox.com/v2/assets/{i}/details"); 
    try:j=json.loads(b);print(i,j.get("Name"),j.get("Creator",{}).get("Name"),j.get("AssetTypeId"))
    except Exception: print(i,s,b[:80])
for u in ["https://apis.roblox.com/toolbox-service/v1/marketplace/10?keyword=school&limit=30&creatorTargetId=1&creatorType=1","https://apis.roblox.com/asset-delivery-api/v1/assetId/507777826","https://thumbnails.roblox.com/v1/users/avatar-bust?userIds=1&size=150x150&format=Png"]:
    s,b=get(u);print(s,u,b[:300])
