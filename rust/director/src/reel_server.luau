-- Builds the cast on the server, where Roblox allows avatars to be created.
local Players = game:GetService("Players")
local Http = game:GetService("HttpService")
local reel = game:GetService("ReplicatedStorage"):WaitForChild("Reel")
local actors = workspace:WaitForChild("Actors")
local Lib = require(reel:WaitForChild("ReelLib"))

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

local function rgb(c)
	return Color3.fromRGB(c[1], c[2], c[3])
end

-- What a character wears and is made of besides its avatar, as `avatar.rs`
-- writes it. Description first, then what only the finished body can take.
local WORN = {
	hair = "Hair", hat = "Hat", face_accessory = "Face", neck = "Neck", shoulders = "Shoulder", front = "Front", back = "Back", waist = "Waist",
	layered_tshirt = "TShirt", layered_shirt = "Shirt", layered_pants = "Pants", jacket = "Jacket", sweater = "Sweater", shorts = "Shorts",
	dress = "DressSkirt", left_shoe = "LeftShoe", right_shoe = "RightShoe",
}
local PLAIN = { shirt = "Shirt", pants = "Pants", tshirt = "GraphicTShirt", face = "Face", head = "Head", torso = "Torso", left_arm = "LeftArm", right_arm = "RightArm", left_leg = "LeftLeg", right_leg = "RightLeg" }
local LIMB = { Head = "Head", UpperTorso = "Torso", Torso = "Torso", LeftUpperArm = "LeftArm", ["Left Arm"] = "LeftArm", RightUpperArm = "RightArm", ["Right Arm"] = "RightArm", LeftUpperLeg = "LeftLeg", ["Left Leg"] = "LeftLeg", RightUpperLeg = "RightLeg", ["Right Leg"] = "RightLeg" }

local function plain(d, slot, id)
	local prop = PLAIN[slot]
	d[prop] = id
	-- (a user's own body part has a description of its own, which would win)
	for _, x in d:GetChildren() do
		if x:IsA("BodyPartDescription") and x.BodyPart.Name == prop then
			x:Destroy()
		end
	end
end

local function dress(d, look)
	local layered = { TShirt = true, Shirt = true, Pants = true, Jacket = true, Sweater = true, Shorts = true, DressSkirt = true, LeftShoe = true, RightShoe = true }
	local off = {}
	for _, slot in look.bare do
		if PLAIN[slot] then
			pcall(plain, d, slot, 0)
		elseif WORN[slot] then
			off[WORN[slot]] = true
		end
	end
	local list, have = {}, {}
	local order = 0
	for _, a in d:GetAccessories(true) do
		if not off[a.AccessoryType.Name] and not have[a.AssetId] then
			have[a.AssetId] = true
			order = math.max(order, a.Order or 0)
			table.insert(list, a)
		end
	end
	for _, i in look.items do
		if PLAIN[i.slot] then
			pcall(plain, d, i.slot, i.id)
		elseif not have[i.id] then
			have[i.id] = true
			local a = { AssetId = i.id, AccessoryType = Enum.AccessoryType[i.type], IsLayered = i.layer ~= nil }
			if i.layer then
				order += 1
				a.Order = order
				a.Puffiness = i.puff or 1
			else
				a.Position = Vector3.new(i.at[1], i.at[2], i.at[3])
				a.Rotation = Vector3.new(i.turn[1], i.turn[2], i.turn[3])
				a.Scale = Vector3.new(i.scale[1], i.scale[2], i.scale[3])
			end
			table.insert(list, a)
		end
	end
	if #list > 0 or next(off) then
		d:SetAccessories(list, true)
	end
	for part, c in look.colors do
		if LIMB[part] then
			d[LIMB[part] .. "Color"] = rgb(c)
		end
	end
	for prop, v in look.build do
		d[prop] = v
	end
end

-- The lowest point of the feet from the middle of the body, by the joints.
local function soles(model, root)
	local at = { [root] = CFrame.new() }
	local joints = {}
	for _, j in model:GetDescendants() do
		if j:IsA("Motor6D") and j.Part0 and j.Part1 then
			table.insert(joints, j)
		end
	end
	for _ = 1, 8 do
		for _, j in joints do
			if at[j.Part0] and not at[j.Part1] then
				at[j.Part1] = at[j.Part0] * j.C0 * j.C1:Inverse()
			end
		end
	end
	local low = 0
	for p, cf in at do
		low = math.min(low, cf.Position.Y - p.Size.Y / 2)
	end
	local h = model:FindFirstChild("Head")
	local head = h and at[h]
	return low, head and head.Position.Y
end

local function grow(x, k)
	if x:IsA("Attachment") then
		x.Position *= k
	elseif x:IsA("SpecialMesh") and x.MeshType == Enum.MeshType.FileMesh then
		x.Scale *= k
	end
end

local function shape(model, root, sizes)
	if not next(sizes) then
		return
	end
	local before = soles(model, root)
	local by = {}
	for name, s in sizes do
		local p = model:FindFirstChild(name)
		if p and p:IsA("BasePart") then
			by[p] = Vector3.new(s[1], s[2], s[3])
		end
	end
	for _, j in model:GetDescendants() do
		if j:IsA("Motor6D") then
			local a, b = by[j.Part0], by[j.Part1]
			if a then
				j.C0 = j.C0 - j.C0.Position + j.C0.Position * a
			end
			if b then
				j.C1 = j.C1 - j.C1.Position + j.C1.Position * b
			end
		elseif j:IsA("Weld") and j.Name == "AccessoryWeld" and j.Part0 and by[j.Part1] then
			-- what is worn there grows along
			local k = by[j.Part1]
			j.C1 = j.C1 - j.C1.Position + j.C1.Position * k
			j.C0 = j.C0 - j.C0.Position + j.C0.Position * k
			j.Part0.Size *= k
			for _, x in j.Part0:GetChildren() do
				grow(x, k)
			end
		end
	end
	for p, k in by do
		p.Size *= k
		for _, x in p:GetChildren() do
			grow(x, k)
		end
	end
	local after, high = soles(model, root)
	model:SetAttribute("ReelLift", before - after)
	model:SetAttribute("ReelHigh", high)
end

local part_of
local function finish(model, root, look)
	shape(model, root, look.shape)
	for name, c in look.colors do
		local p = model:FindFirstChild(name)
		if p and p:IsA("BasePart") then
			p.Color = rgb(c)
		end
	end
	for name, m in look.materials do
		local p = model:FindFirstChild(name)
		if p and p:IsA("BasePart") then
			p.Material = Enum.Material[m[1]]
			p.MaterialVariant = m[2]
			-- (a picture over the whole body would hide it)
			if p:IsA("MeshPart") then
				p.TextureID = ""
			end
			local s = p:FindFirstChildOfClass("SurfaceAppearance")
			if s then
				s:Destroy()
			end
		end
	end
	if look.fade > 0 then
		for _, x in model:GetDescendants() do
			if x:IsA("BasePart") and x ~= root or x:IsA("Decal") then
				x.Transparency = 1 - (1 - x.Transparency) * (1 - look.fade)
			end
		end
	end
	-- Their own things fit the size they are.
	local chest = model:FindFirstChild("UpperTorso") or model:FindFirstChild("Torso")
	local fit = chest and math.clamp(chest.Size.X / 2, 0.3, 6) or 1
	local head = model:FindFirstChild("Head")
	local brow = head and math.clamp(head.Size.Y / (model:FindFirstChild("Torso") and 1 or 1.2), 0.2, 8) or fit
	local bodice = fit
	for _, o in look.made do
		local limb, on = Lib.hold(model, o.hold)
		fit = limb == head and brow or bodice
		if limb then
			local m = Instance.new("Model")
			m.Name = o.id
			local org = Lib.origin(o.o, 0)
			local base = on * CFrame.new(org.Position * fit) * (org - org.Position)
			local rels, most = {}, 0.1
			for i, s in o.parts do
				local p = part_of(s)
				local rel = org:ToObjectSpace(p.CFrame)
				rels[i] = { p, rel }
				most = math.max(most, rel.Position.Magnitude)
			end
			for _, r in rels do
				local p, rel = r[1], r[2]
				p.Size *= fit
				Lib.wear(p, limb, base, rel - rel.Position + rel.Position * fit, o.sway, rel.Position.Magnitude / most)
				p.Parent = m
			end
			m.Parent = model
		end
	end
	if look.glow then
		local h = Instance.new("Highlight")
		h.FillColor, h.OutlineColor = rgb(look.glow), rgb(look.glow)
		h.FillTransparency, h.OutlineTransparency = 0.8, 0.2
		h.DepthMode = Enum.HighlightDepthMode.Occluded
		h.Parent = model
		local l = Instance.new("PointLight")
		l.Color, l.Range, l.Brightness = rgb(look.glow), 14, 1.6
		l.Parent = chest or root
	end
end

local latest = {}
local function make(c, token)
	local d = describe(c)
	local look = c.look
	if look then
		dress(d, look)
	end
	if c.face and c.face ~= 0 then
		d.Face = c.face
	end
	d.HeightScale *= c.scale
	d.WidthScale *= c.scale
	d.DepthScale *= c.scale
	-- (a child's head is large and a tall man's isn't; a giant's grows along)
	d.HeadScale *= c.scale > 1.25 and c.scale / 1.25 or c.scale < 0.75 and c.scale / 0.75 or 1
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
	if look then
		local fine, why = pcall(finish, model, root, look)
		if not fine then
			warn("Reel: part of the look of " .. c.id .. " is missing: " .. tostring(why))
		end
	end
	root.Anchored = true
	model:PivotTo(CFrame.new(0, 3000, 0))
	model:SetAttribute("ReelParts", #model:GetDescendants())
	model:SetAttribute("ReelN", c.n or 0)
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

local MESH = { [0] = Enum.MeshType.Sphere, [2] = Enum.MeshType.Cylinder }
local SHAPES = { [0] = Enum.PartType.Ball, [2] = Enum.PartType.Cylinder, [3] = Enum.PartType.Wedge }

-- A part as `live::spec` describes it.
local function fill(p, s)
	p.Name = s.n
	p.Shape = not s.f and SHAPES[s.sh] or Enum.PartType.Block
	if s.f then
		local m = Instance.new("SpecialMesh")
		m.MeshType = MESH[s.sh]
		m.Parent = p
	end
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
end

function part_of(s)
	local p = Instance.new("Part")
	p.TopSurface = Enum.SurfaceType.Smooth
	p.BottomSurface = Enum.SurfaceType.Smooth
	fill(p, s)
	return p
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
	fill(p, s)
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
	local tilt = s.tilt or { 0, 0 }
	local at = CFrame.new(s.at[1], s.at[2], s.at[3]) * Lib.angles(tilt[1], s.yaw, tilt[2])
	local k = s.size and Vector3.new(s.size[1], s.size[2], s.size[3])
	for _, p in m:GetDescendants() do
		if p:IsA("BasePart") then
			p.Anchored = true
			local cf = p.CFrame
			if k then
				local more = Lib.grown(cf, k)
				p.Size *= more
				for _, x in p:GetChildren() do
					grow(x, more)
					if x:IsA("Light") then
						x.Range *= (k.X * k.Y * k.Z) ^ (1 / 3)
					end
				end
				cf = cf - cf.Position + cf.Position * k
			end
			p.CFrame = at * cf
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
		c.n = job.n
		task.spawn(function()
			local ok, e = pcall(make, c, token)
			if not ok then
				warn("Reel: " .. c.id .. ": " .. tostring(e))
				local old = actors:FindFirstChild(c.id)
				if old then
					old:SetAttribute("ReelN", c.n)
				end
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
