-- Builds the cast on the server, where Roblox allows avatars to be created.
local Players = game:GetService("Players")
local Http = game:GetService("HttpService")
local reel = game:GetService("ReplicatedStorage"):WaitForChild("Reel")
local actors = workspace:WaitForChild("Actors")

local function outfit(c)
	local a = c.avatar
	local d = Instance.new("HumanoidDescription")
	local skin = Color3.fromRGB(a.skin[1], a.skin[2], a.skin[3])
	for _, p in { "Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg" } do
		d[p .. "Color"] = skin
	end
	if a.shirt ~= 0 then d.Shirt = a.shirt end
	if a.pants ~= 0 then d.Pants = a.pants end
	if a.face ~= 0 then d.Face = a.face end
	if #a.hair > 0 then d.HairAccessory = table.concat(a.hair, ",") end
	if #a.hats > 0 then d.HatAccessory = table.concat(a.hats, ",") end
	return d
end

local function describe(c)
	if c.avatar.kind == "user" then
		local ok, d = pcall(Players.GetHumanoidDescriptionFromUserId, Players, c.avatar.user_id)
		if ok and d then
			return d
		end
		warn("Reel: avatar of user " .. c.avatar.user_id .. " didn't load: " .. tostring(d))
		return Instance.new("HumanoidDescription")
	end
	return outfit(c)
end

local latest = {}
local function make(c, token)
	local d = describe(c)
	if c.face and c.face ~= 0 then
		d.Face = c.face
	end
	d.HeightScale *= c.scale
	d.WidthScale *= c.scale
	d.DepthScale *= c.scale
	local rig = Enum.HumanoidRigType[c.rig]
	local ok, model = pcall(Players.CreateHumanoidModelFromDescription, Players, d, rig)
	if not ok or not model then
		warn("Reel: " .. c.id .. " couldn't be built with its look: " .. tostring(model))
		model = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), rig)
	end
	model.Name = c.id
	local hum = model:FindFirstChildOfClass("Humanoid")
	hum.DisplayName = c.name
	hum.DisplayDistanceType = Enum.HumanoidDisplayDistanceType.None
	hum.HealthDisplayType = Enum.HumanoidHealthDisplayType.AlwaysOff
	if not hum:FindFirstChildOfClass("Animator") then
		Instance.new("Animator").Parent = hum
	end
	for _, x in model:GetDescendants() do
		if x:IsA("LuaSourceContainer") then
			x:Destroy()
		elseif x:IsA("BasePart") then
			x.CanCollide = false
			x.CanQuery = false
		end
	end
	local root = model:FindFirstChild("HumanoidRootPart")
	root.Anchored = true
	model:PivotTo(CFrame.new(0, 3000, 0))
	model:SetAttribute("ReelParts", #model:GetDescendants())
	-- (while its look loaded, it may have been changed again or dropped)
	if token and latest[c.id] ~= token then
		model:Destroy()
		return
	end
	local old = actors:FindFirstChild(c.id)
	if old then
		old:Destroy()
	end
	model.Parent = actors
end

-- Changes to a film that is being made, from `live.rs`. Parts are known by
-- their model and their number there.
local sets = workspace:WaitForChild("Sets")
local made = {}

local function folder_of(model, key)
	local m = sets:FindFirstChild(model)
	if not m then
		m = Instance.new("Model")
		m.Name = model
		m.Parent = sets
	end
	local name = string.match(key, "^(.-)/") or "Parts"
	local f = m:FindFirstChild(name)
	if not f then
		f = Instance.new("Folder")
		f.Name = name
		f.Parent = m
	end
	return f
end

local SHAPES = { [0] = Enum.PartType.Ball, [2] = Enum.PartType.Cylinder, [3] = Enum.PartType.Wedge }
local function rgb(c)
	return Color3.fromRGB(c[1], c[2], c[3])
end

local function put(model, key, s)
	local id = model .. "|" .. key
	local p = made[id]
	local new = p == nil
	if new then
		p = Instance.new("Part")
		p.Anchored = true
		p.TopSurface = Enum.SurfaceType.Smooth
		p.BottomSurface = Enum.SurfaceType.Smooth
		p:SetAttribute("k", key)
	else
		p:ClearAllChildren()
	end
	p.Name = s.n
	p.Shape = SHAPES[s.sh] or Enum.PartType.Block
	p.Size = Vector3.new(s.s[1], s.s[2], s.s[3])
	local r = s.r
	if r then
		p.CFrame = CFrame.new(s.c[1], s.c[2], s.c[3], r[1], r[2], r[3], r[4], r[5], r[6], r[7], r[8], r[9])
	else
		p.CFrame = CFrame.new(s.c[1], s.c[2], s.c[3])
	end
	p.Color = rgb(s.col)
	p.Material = Enum.Material[s.mat]
	p.MaterialVariant = s.v or ""
	p.Transparency = s.t
	p.CastShadow = s.sd
	if s.l then
		local l = Instance.new("PointLight")
		l.Range, l.Brightness, l.Color = s.l[1], s.l[2], rgb(s.l[3])
		l.Parent = p
	end
	if s.w then
		local g = Instance.new("SurfaceGui")
		g.Name = "Writing"
		g.Face = s.w[3] and Enum.NormalId.Back or Enum.NormalId.Front
		g.SizingMode = Enum.SurfaceGuiSizingMode.PixelsPerStud
		g.PixelsPerStud = 40
		local t = Instance.new("TextLabel")
		t.Name = "Text"
		t.Size, t.Position = UDim2.fromScale(0.92, 0.8), UDim2.fromScale(0.04, 0.1)
		t.BackgroundTransparency = 1
		t.TextColor3 = rgb(s.w[2])
		t.TextScaled = true
		t.Text = s.w[1]
		t.Parent = g
		g.Parent = p
	end
	if new then
		made[id] = p
		p.Parent = folder_of(model, key)
	end
end

local function bring(name, s)
	local old = sets:FindFirstChild(name)
	if old then
		old:Destroy()
	end
	local stock = game:GetService("ServerStorage"):FindFirstChild("Stock")
	local from = stock and stock:FindFirstChild(s.model)
	if not from then
		return
	end
	local m = from:Clone()
	m.Name = name
	local at = CFrame.new(s.at[1], s.at[2], s.at[3]) * CFrame.Angles(0, math.rad(s.yaw), 0)
	for _, p in m:GetDescendants() do
		if p:IsA("BasePart") then
			p.Anchored = true
			p.CFrame = at * p.CFrame
		end
	end
	m.Parent = sets
end

function shared.ReelBuild(text)
	local job = Http:JSONDecode(text)
	for _, name in job.clear or {} do
		local m = sets:FindFirstChild(name)
		if m then
			m:Destroy()
		end
		for id in made do
			if string.sub(id, 1, #name + 1) == name .. "|" then
				made[id] = nil
			end
		end
	end
	for _, g in job.gone or {} do
		local id = g[1] .. "|" .. g[2]
		if made[id] then
			made[id]:Destroy()
			made[id] = nil
		end
	end
	for _, p in job.parts or {} do
		put(p[1], p[2], p[3])
	end
	for _, p in job.props or {} do
		bring(p[1], p[2])
	end
	for _, id in job.drop or {} do
		latest[id] = nil
		local m = actors:FindFirstChild(id)
		if m then
			m:Destroy()
		end
	end
	for _, c in job.cast or {} do
		local token = {}
		latest[c.id] = token
		task.spawn(function()
			local ok, e = pcall(make, c, token)
			if not ok then
				warn("Reel: " .. c.id .. ": " .. tostring(e))
			end
		end)
	end
end

local cast = Http:JSONDecode(reel:WaitForChild("Cast").Value)
local left = #cast
for _, c in cast do
	task.spawn(function()
		local ok, e = pcall(make, c)
		if not ok then
			warn("Reel: " .. c.id .. ": " .. tostring(e))
		end
		left -= 1
	end)
end
while left > 0 do
	task.wait(0.05)
end
workspace:SetAttribute("ReelCast", #cast)
