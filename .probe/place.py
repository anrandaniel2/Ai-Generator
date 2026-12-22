S='''
local Players=game:GetService("Players")
local AS=game:GetService("InsertService")
local function spawnUser(uid,x,anim)
  local ok,m=pcall(function() return Players:CreateHumanoidModelFromUserId(uid) end)
  print("user",uid,ok,m)
  if not ok then return end
  m.Parent=workspace m:PivotTo(CFrame.new(x,3,0)*CFrame.Angles(0,math.pi,0)) m.PrimaryPart.Anchored=true
  local a=Instance.new("Animation") a.AnimationId="rbxassetid://"..anim
  local hum=m:FindFirstChildOfClass("Humanoid")
  print("rig",hum.RigType,#m:GetDescendants())
  local an=hum:FindFirstChildOfClass("Animator") or Instance.new("Animator",hum)
  local t=an:LoadAnimation(a) t.Looped=true t:Play() task.wait(1) print("anim",anim,t.Length,t.IsPlaying,t.Priority)
end
print("PROBE start")
spawnUser(1,-9,507777826) spawnUser(156,-3,507770818) spawnUser(261,3,507771019) spawnUser(48103520,9,507770239)
print("PROBE end")
'''
C='''
local cam=workspace.CurrentCamera
game:GetService("RunService"):BindToRenderStep("c",Enum.RenderPriority.Last.Value,function() cam.CameraType=Enum.CameraType.Scriptable cam.CFrame=CFrame.lookAt(Vector3.new(0,6,-20),Vector3.new(0,3,0)) end)
'''
import html
def item(c,n,p="",k=""): return f'<Item class="{c}" referent="R{abs(hash((c,n)))}"><Properties><string name="Name">{n}</string>{p}</Properties>{k}</Item>'
def src(s): return f'<ProtectedString name="Source"><![CDATA[{s}]]></ProtectedString>'
base='<bool name="Anchored">true</bool><Vector3 name="size"><X>200</X><Y>1</Y><Z>200</Z></Vector3><CoordinateFrame name="CFrame"><X>0</X><Y>-0.5</Y><Z>0</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame>'
open("probe.rbxlx","w").write('<roblox version="4">'+item("Workspace","Workspace",k=item("Part","Base",base))+item("Players","Players",'<bool name="CharacterAutoLoads">false</bool>')+item("ServerScriptService","ServerScriptService",k=item("Script","S",src(S)))+item("StarterPlayer","StarterPlayer",k=item("StarterPlayerScripts","StarterPlayerScripts",k=item("LocalScript","L",src(C))))+'</roblox>')
