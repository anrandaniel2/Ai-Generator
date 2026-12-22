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

local function make(c)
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
	model.Parent = actors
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
