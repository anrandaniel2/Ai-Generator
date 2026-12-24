-- Performs the film: poses the cast, moves the camera, and shows lines,
-- sounds and effects for the current time. The host (Roblox Creator) drives it
-- through attributes of Workspace; on its own it plays from the start.
--   ReelPlaying  boolean   running or paused
--   ReelSeek     number    jump there (cleared when done)
--   ReelTime     number    where it is
--   ReelReady    boolean   everyone and everything has loaded
--   ReelOrbit    number    preview: degrees to turn around the subject
--   ReelZoom     number    preview: distance factor
--   ReelCam      string    look from here instead: position, a point, fov
--   ReelLoop     bool      goes on at the end; whoever watches seeks back
--   ReelVersion  number    the last change (`shared.ReelApply`) on show
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local Http = game:GetService("HttpService")
local Lighting = game:GetService("Lighting")
local SoundService = game:GetService("SoundService")
local KSP = game:GetService("KeyframeSequenceProvider")
local reel = game:GetService("ReplicatedStorage"):WaitForChild("Reel")
local Lib = require(reel:WaitForChild("ReelLib"))

pcall(function()
	game:GetService("StarterGui"):SetCoreGuiEnabled(Enum.CoreGuiType.All, false)
end)

local scenes = {}
for _, v in reel:WaitForChild("Scenes"):GetChildren() do
	table.insert(scenes, v)
end
table.sort(scenes, function(a, b)
	return a.Name < b.Name
end)
for i, v in scenes do
	scenes[i] = Http:JSONDecode(v.Value)
	for _, a in scenes[i].actors do
		Lib.prepare(a.motion)
	end
end
local clips = Http:JSONDecode(reel:WaitForChild("Clips").Value)
local total = 0
for _, s in scenes do
	total = math.max(total, s.t0 + s.dur)
end
workspace:SetAttribute("ReelLength", total)

-- Screen -------------------------------------------------------------------

local gui = Instance.new("ScreenGui")
gui.Name = "Reel"
gui.IgnoreGuiInset = true
gui.ResetOnSpawn = false
gui.DisplayOrder = 10
local function frame(props)
	local f = Instance.new("Frame")
	f.BorderSizePixel = 0
	for k, v in props do
		f[k] = v
	end
	f.Parent = gui
	return f
end
local function label(props)
	local l = Instance.new("TextLabel")
	l.BackgroundTransparency = 1
	l.TextColor3 = Color3.new(1, 1, 1)
	l.TextStrokeColor3 = Color3.new(0, 0, 0)
	l.Font = Enum.Font.GothamBold
	l.TextScaled = true
	l.TextWrapped = true
	for k, v in props do
		l[k] = v
	end
	l.Parent = gui
	return l
end
local speaker = label({ Size = UDim2.fromScale(0.6, 0.042), Position = UDim2.fromScale(0.2, 0.795), TextStrokeTransparency = 0.4, TextColor3 = Color3.fromRGB(255, 214, 102), ZIndex = 4 })
local words = label({ Size = UDim2.fromScale(0.72, 0.085), Position = UDim2.fromScale(0.14, 0.84), TextStrokeTransparency = 0.3, ZIndex = 4, TextYAlignment = Enum.TextYAlignment.Top })
local limit = Instance.new("UITextSizeConstraint")
limit.Parent = words
local title = label({ Size = UDim2.fromScale(0.8, 0.12), Position = UDim2.fromScale(0.1, 0.16), ZIndex = 6, TextTransparency = 1 })
local curtain = frame({ Size = UDim2.fromScale(1, 1), BackgroundColor3 = Color3.new(0, 0, 0), ZIndex = 5 })
gui.Parent = Players.LocalPlayer:WaitForChild("PlayerGui")

-- Cast ---------------------------------------------------------------------

while workspace:GetAttribute("ReelCast") == nil do
	task.wait(0.05)
end
local actors = {}
local seen = {}
local function whole(m)
	seen[m] = seen[m] or os.clock()
	return #m:GetDescendants() >= (m:GetAttribute("ReelParts") or 0) or os.clock() - seen[m] > 2
end
local function join(m)
	local hum = m:FindFirstChildOfClass("Humanoid")
	local root = m:FindFirstChild("HumanoidRootPart")
	if hum and root then
		local r15 = hum.RigType == Enum.HumanoidRigType.R15
		actors[m.Name] = {
			model = m,
			root = root,
			head = m:FindFirstChild("Head"),
			animator = hum:FindFirstChildOfClass("Animator"),
			-- (longer or shorter legs than its body came with)
			stand = (r15 and hum.HipHeight + root.Size.Y / 2 or 3) + (m:GetAttribute("ReelLift") or 0),
			sit = r15 and root.Size.Y / 2 + 0.42 * hum.HipHeight / 2 or 1.5,
			r15 = r15,
			tracks = {},
			parts = {},
			cloth = {},
			lamps = {},
			extra = {},
			high = m:GetAttribute("ReelHigh"),
			size = 1,
			hidden = 0,
		}
		local a = actors[m.Name]
		a.tall, a.low = a.stand, a.sit
		for _, p in m:GetDescendants() do
			if p:IsA("BasePart") then
				table.insert(a.parts, p)
			elseif p:IsA("Weld") and p:GetAttribute("sway") then
				table.insert(a.cloth, { p, p.C0, p:GetAttribute("sway"), p:GetAttribute("deep") })
			elseif p:IsA("Light") then
				table.insert(a.lamps, { p, p.Brightness })
			end
		end
	end
end
-- Who has come, and who is gone: the cast can change while a film is made.
local function roster(first)
	for _, m in workspace.Actors:GetChildren() do
		local a = actors[m.Name]
		if (not a or a.model ~= m) and (first or whole(m)) then
			join(m)
		end
	end
	for name, a in actors do
		if a.model.Parent ~= workspace.Actors then
			actors[name] = nil
		end
	end
end
workspace:WaitForChild("Actors")
roster(true)

-- Animations ---------------------------------------------------------------

local LOWER = {
	Torso = true, ["Left Leg"] = true, ["Right Leg"] = true,
	LowerTorso = true,
	LeftUpperLeg = true, LeftLowerLeg = true, LeftFoot = true,
	RightUpperLeg = true, RightLowerLeg = true, RightFoot = true,
}
local uris = {}

-- The clip with its legs and hips silenced, for playing over a sit or walk.
local function upper_only(uri, source)
	local seq = source or KSP:GetKeyframeSequenceAsync(uri)
	seq = seq:Clone()
	for _, p in seq:GetDescendants() do
		if p:IsA("Pose") and LOWER[p.Name] then
			p.Weight = 0
		end
	end
	return KSP:RegisterKeyframeSequence(seq)
end

local function uri_of(id, upper)
	local key = id .. (upper and "u" or "")
	if uris[key] then
		return uris[key]
	end
	local entry = clips[tostring(id)]
	local uri = entry and entry.uri or "rbxassetid://" .. id
	local source = nil
	if string.sub(uri, 1, 6) == "local:" then
		source = reel:FindFirstChild("clip_" .. string.sub(uri, 7))
		uri = KSP:RegisterKeyframeSequence(source)
	end
	if upper then
		local ok, r = pcall(upper_only, uri, source)
		if ok then
			uri = r
		else
			warn("Reel: animation " .. id .. " plays on the whole body: " .. tostring(r))
		end
	end
	uris[key] = uri
	return uri
end

local function track(actor, c)
	local key = c.id .. (c.upper and "u" or "") .. c.pri
	local t = actor.tracks[key]
	if not t then
		local a = Instance.new("Animation")
		a.AnimationId = uri_of(c.id, c.upper)
		-- (that can take a while: someone else may have been quicker)
		if actor.tracks[key] then
			return actor.tracks[key], key
		end
		t = actor.animator:LoadAnimation(a)
		t.Priority = Enum.AnimationPriority[c.pri]
		t.Looped = true
		actor.tracks[key] = t
	end
	return t, key
end

-- A track for right now, or nil while it is fetched: a frame can't wait.
local asked = {}
local function at_hand(actor, c)
	local key = c.id .. (c.upper and "u" or "") .. c.pri
	local t = actor.tracks[key]
	if not t then
		local mine = asked[actor] or {}
		asked[actor] = mine
		if not mine[key] then
			mine[key] = true
			task.spawn(pcall, track, actor, c)
		end
	end
	return t, key
end

-- Cloth hangs, waves and flies behind whoever runs.
local function swing(cloth, motion, t)
	if #cloth == 0 then
		return
	end
	local x, z = Lib.position(motion, t - 0.12)
	local x2, z2 = Lib.position(motion, t + 0.12)
	local speed = math.sqrt((x2 - x) ^ 2 + (z2 - z) ^ 2) / 0.24
	for _, c in cloth do
		c[1].C0 = c[2] * Lib.flutter(t, speed, c[3], c[4])
	end
end

local held = nil
local function pose(actor, a, t, x0, run)
	local px, pz = Lib.position(a.motion, t)
	local turn = 0
	if held and held.who == a.id then
		px, pz, turn = px + held.by.X, pz + held.by.Z, math.rad(held.yaw)
	end
	local sit, seat = Lib.sitting(a.motion, t)
	local at = CFrame.new(px + x0, 0, pz) * CFrame.Angles(0, Lib.facing(a.motion, t) + turn, 0)
	local size, fade, glow = 1, 0, 1
	local by, spin = Vector3.zero, CFrame.new()
	if run then
		local s
		by, spin, s = Lib.moved(run, t)
		size = math.clamp(s.X, 0.02, 50)
		local moment = Lib.moment(run, t)
		fade, glow = Lib.number(run, "fade", moment, 0), Lib.number(run, "glow", moment, 1)
	end
	if math.abs(size - actor.size) > 0.002 * actor.size then
		if pcall(actor.model.ScaleTo, actor.model, size) then
			actor.size = size
			actor.stand, actor.sit = actor.tall * size, actor.low * size
			for _, c in actor.cloth do
				c[2] = c[2] - c[2].Position + c[2].Position * (size / (c[5] or 1))
				c[5] = size
			end
		end
	end
	actor.fade = fade
	for _, l in actor.lamps do
		l[1].Brightness = l[2] * glow
	end
	local y = actor.stand + (seat + actor.sit - actor.stand) * sit
	at += Vector3.new(0, y, 0) + by
	if run then
		local pivot = Vector3.new(run.pv[1], run.pv[2], run.pv[3])
		at = at * CFrame.new(pivot) * spin * CFrame.new(-pivot)
	end
	actor.root.CFrame = at
	swing(actor.cloth, a.motion, t)
	swing(actor.extra, a.motion, t)
	local want = {}
	for _, c in a.clips do
		local tr, key = at_hand(actor, c)
		if tr then
			local len = tr.Length > 0 and tr.Length or c.len
			local w, at = Lib.clip(c, a.motion, t, len)
			-- the same clip twice in a scene shares a track: the live one wins
			if w > 0.001 and (not want[key] or want[key][2] < w) then
				want[key] = { tr, w, at }
			end
		end
	end
	for key, tr in actor.tracks do
		local v = want[key]
		if v then
			if not tr.IsPlaying then
				tr:Play(0, v[2], 0)
			end
			tr:AdjustWeight(v[2], 0)
			tr:AdjustSpeed(0)
			tr.TimePosition = v[3]
		elseif tr.IsPlaying then
			tr:Stop(0)
		end
	end
end

-- Everything is loaded before the film starts: a pose that arrives late
-- would show as a T-pose.
local missing = {}
for _, s in scenes do
	for _, a in s.actors do
		local actor = actors[a.id]
		if actor then
			for _, c in a.clips do
				local ok, e = pcall(track, actor, c)
				if not ok then
					missing[c.id] = tostring(e)
				end
			end
		end
	end
end
local deadline = os.clock() + 25
local function loading()
	for _, actor in actors do
		for _, t in actor.tracks do
			if t.Length == 0 then
				return true
			end
		end
	end
	return false
end
while loading() and os.clock() < deadline do
	task.wait(0.1)
end
for _, s in scenes do
	for _, a in s.actors do
		for _, c in a.clips do
			local actor = actors[a.id]
			if actor then
				local t = track(actor, c)
				if t.Length == 0 then
					missing[c.id] = "didn't load"
				end
			end
		end
	end
end
local lost = {}
for id in missing do
	table.insert(lost, tostring(id))
end
workspace:SetAttribute("ReelMissing", table.concat(lost, ","))

-- Sounds -------------------------------------------------------------------

local function orchestra(s)
	for _, c in s.sfx do
		local snd = Instance.new("Sound")
		snd.SoundId = c.id
		snd.Volume = c.vol
		snd.Looped = c.loop
		snd.Parent = SoundService
		c.sound = snd
	end
end
for _, s in scenes do
	orchestra(s)
end

local function sounds(scene, t, playing)
	-- somebody speaks: long sounds make room (as in `Sfx::talk`)
	local talk = 0
	for _, c in scene and scene.sfx or {} do
		if c.voice then
			talk = math.max(talk, math.clamp(math.min((t - c.t0 + 0.3) / 0.3, (c.t1 - 0.3 - t) / 0.4), 0, 1))
		end
	end
	for _, s in scenes do
		for _, c in s.sfx do
			local on = playing and s == scene and t >= c.t0 and t < c.t1
			if on and not c.on then
				c.on = true
				c.sound.TimePosition = math.max(0, t - c.t0)
				c.sound:Play()
			elseif not on and c.on then
				c.on = false
				c.sound:Stop()
			end
			if c.on then
				-- music leaves with the scene, not with a click
				local low = if not c.voice and c.t1 - c.t0 > 5 then 1 - 0.6 * talk else 1
				c.sound.Volume = c.vol * low * math.clamp((c.t1 - t) / 0.6, 0, 1)
			end
		end
	end
end

-- Effects ------------------------------------------------------------------

local WEATHER = {
	rain = { "rbxasset://textures/particles/sparkles_main.dds", 420, 0.9, Vector3.new(0, -70, 0), 0.35, Color3.fromRGB(190, 210, 235), 6 },
	snow = { "rbxasset://textures/particles/sparkles_main.dds", 130, 6, Vector3.new(1, -5, 0), 0.35, Color3.new(1, 1, 1), 0 },
	leaves = { "rbxasset://textures/particles/sparkles_main.dds", 26, 7, Vector3.new(5, -4, 1), 0.5, Color3.fromRGB(226, 140, 60), 0 },
	dust = { "rbxasset://textures/particles/smoke_main.dds", 14, 6, Vector3.new(0.6, 0.3, 0), 0.2, Color3.fromRGB(255, 236, 200), 0 },
	confetti = { "rbxasset://textures/particles/sparkles_main.dds", 170, 5, Vector3.new(0, -7, 0), 0.4, nil, 0 },
	sparkles = { "rbxasset://textures/particles/sparkles_main.dds", 45, 2.2, Vector3.new(0, 3, 0), 0.45, Color3.fromRGB(255, 226, 130), 0 },
}
local PARTY = { Color3.fromRGB(255, 92, 92), Color3.fromRGB(92, 170, 255), Color3.fromRGB(255, 214, 80), Color3.fromRGB(120, 220, 130) }
local rigs = {}

local function weather(e)
	if rigs[e] then
		return rigs[e]
	end
	local w = WEATHER[e.kind]
	local wide = e.kind == "sparkles" and 6 or 50
	local box = Instance.new("Part")
	box.Name = e.kind
	box.Anchored = true
	box.CanCollide = false
	box.CanQuery = false
	box.Transparency = 1
	box.Size = Vector3.new(wide, 1, wide)
	local out = { box = box }
	for i = 1, w[6] and 1 or #PARTY do
		local p = Instance.new("ParticleEmitter")
		p.Texture = w[1]
		p.Rate = 0
		p.Lifetime = NumberRange.new(w[3] * 0.8, w[3])
		p.Speed = NumberRange.new(0)
		p.Acceleration = e.kind == "rain" and Vector3.zero or w[4] * 0.2
		p.VelocityInheritance = 0
		p.EmissionDirection = w[4].Y < 0 and Enum.NormalId.Bottom or Enum.NormalId.Top
		p.Speed = NumberRange.new(math.abs(w[4].Y) * 0.8, math.abs(w[4].Y))
		p.SpreadAngle = Vector2.new(e.kind == "rain" and 2 or 18, e.kind == "rain" and 2 or 18)
		p.Rotation = NumberRange.new(0, 360)
		p.RotSpeed = NumberRange.new(-60, 60)
		p.Size = NumberSequence.new(w[5])
		p.Color = ColorSequence.new(w[6] or PARTY[i])
		p.LightEmission = e.kind == "sparkles" and 0.9 or 0.2
		p.Transparency = NumberSequence.new(e.kind == "dust" and 0.75 or 0.25)
		pcall(function()
			p.Squash = NumberSequence.new(w[7] * 0.4)
		end)
		p.Parent = box
		table.insert(out, { p, w[2] / (w[6] and 1 or #PARTY) })
	end
	box.Parent = workspace
	rigs[e] = out
	return out
end

local function spotlight(e)
	if rigs[e] then
		return rigs[e]
	end
	local box = Instance.new("Part")
	box.Anchored, box.CanCollide, box.CanQuery = true, false, false
	box.Transparency = 1
	box.Size = Vector3.one
	local s = Instance.new("SpotLight")
	s.Face = Enum.NormalId.Bottom
	s.Angle = 34
	s.Range = 40
	s.Brightness = 0
	s.Color = Color3.fromRGB(255, 246, 224)
	s.Shadows = true
	s.Parent = box
	box.Parent = workspace
	rigs[e] = { box = box, light = s }
	return rigs[e]
end

-- The project's own particle effects, built from what `vfx.rs` reads.

local FACES = { "Right", "Top", "Back", "Left", "Bottom", "Front" }
local SIZES = { Size = true, Speed = true, Acceleration = true, Width0 = true, Width1 = true, CurveSize0 = true, CurveSize1 = true, Range = true, ZOffset = true, RiseVelocity = true }

local function painted(r, g, b, tint)
	if not tint then
		return Color3.new(r, g, b)
	end
	-- (what is nearly white stays the brightest)
	local v = math.max(r, g, b)
	local pale = v > 0 and math.min(r, g, b) / v or 0
	local c = Color3.fromRGB(tint[1], tint[2], tint[3])
	c = c:Lerp(Color3.new(1, 1, 1), pale * 0.35)
	return Color3.new(c.R * v, c.G * v, c.B * v)
end

-- A property from data; lengths grow with the effect.
local function value(thing, key, v, k, tint)
	local long = SIZES[key] and k or 1
	if type(v) == "number" then
		return v * long
	elseif type(v) ~= "table" then
		return v
	elseif v.e then
		if key == "EmissionDirection" or key == "Face" then
			return Enum.NormalId[FACES[v.e + 1] or "Top"]
		end
		for _, item in thing[key].EnumType:GetEnumItems() do
			if item.Value == v.e then
				return item
			end
		end
		return thing[key]
	elseif v.v2 then
		return Vector2.new(v.v2[1], v.v2[2])
	elseif v.v3 then
		return Vector3.new(v.v3[1], v.v3[2], v.v3[3]) * long
	elseif v.rgb then
		return painted(v.rgb[1], v.rgb[2], v.rgb[3], tint)
	elseif v.nr then
		return NumberRange.new(v.nr[1] * long, v.nr[2] * long)
	elseif v.ns then
		local keys = {}
		for i, n in v.ns do
			keys[i] = NumberSequenceKeypoint.new(n[1], n[2] * long, (n[3] or 0) * long)
		end
		return NumberSequence.new(keys)
	elseif v.cs then
		local keys = {}
		for i, n in v.cs do
			keys[i] = ColorSequenceKeypoint.new(n[1], painted(n[2], n[3], n[4], tint))
		end
		return ColorSequence.new(keys)
	end
	return nil
end

local function assemble(e)
	local v = e.vfx
	local k = v.s
	local box = Instance.new("Model")
	box.Name = "vfx"
	local r = { box = box, vfx = true, parts = {}, puffs = {}, lamps = {} }
	local function ghost(size)
		local p = Instance.new("Part")
		p.Anchored, p.CanCollide, p.CanQuery, p.CanTouch, p.CastShadow = true, false, false, false, false
		p.Transparency = 1
		p.Size = size
		return p
	end
	for _, h in v.spec do
		local t = h.turn
		local at = h.at
		local offset = t and CFrame.new(at[1] * k, at[2] * k, at[3] * k, t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9]) or CFrame.new(at[1] * k, at[2] * k, at[3] * k)
		local part = ghost(h.size and Vector3.new(h.size[1], h.size[2], h.size[3]) * k or Vector3.one * 0.2)
		local point = part
		if not h.size then
			point = Instance.new("Attachment")
			point.Parent = part
		end
		table.insert(r.parts, { part, offset })
		for _, m in h.make do
			local ok, thing = pcall(Instance.new, m.c)
			if ok then
				for key, x in m.p do
					pcall(function()
						thing[key] = value(thing, key, x, k, v.tint)
					end)
				end
				if m.c == "Beam" then
					local a, b = Instance.new("Attachment"), Instance.new("Attachment")
					b.Position = Vector3.new(m.to[1], m.to[2], m.to[3]) * k
					a.Parent, b.Parent = part, part
					thing.Attachment0, thing.Attachment1 = a, b
					thing.Parent = part
					table.insert(r.lamps, thing)
				elseif m.c == "ParticleEmitter" then
					thing.Enabled = false
					thing.TimeScale = 0
					thing.Parent = point
					table.insert(r.puffs, { thing, m.emit, m.delay or 0, thing.Lifetime.Max })
				elseif thing:IsA("Light") then
					thing.Enabled = false
					thing.Parent = part
					table.insert(r.lamps, thing)
				else
					thing.Enabled = false
					thing.Parent = part
					table.insert(r.lamps, thing)
				end
			end
		end
		part.Parent = box
	end
	return r
end

-- When a burst goes off last at or before `t`, and how often it has.
local function gone_off(e, delay, t)
	local first = e.t0 + delay
	if t < first then
		return nil, 0
	end
	local every = e.vfx.every
	if every <= 0 then
		return first, 1
	end
	local n = math.floor((math.min(t, e.t1 - 0.05) - first) / every + 1e-4)
	if n < 0 then
		return nil, 0
	end
	return first + n * every, n + 1
end

-- Particles as they are some seconds after they came. In the app the host does
-- it, as only Roblox's own scripts may; elsewhere they start when they are seen.
local function age(puff, seconds)
	local ages = shared.ReelAges
	if ages and seconds > 0.01 then
		table.insert(ages, { puff, math.round(seconds * 60) })
	end
end

-- The track that moves a whole thing or a character, if one does.
local function moving(scene, model, who)
	for _, r in scene.tracks or {} do
		if model and r.m == model and not r.k or who and r.who == who then
			return r
		end
	end
	return nil
end

local function sparkle(scene, e, t, playing)
	local r = rigs[e]
	local late = e.t1 + (r and r.tail or 0)
	if t < e.t0 or t > late then
		if r then
			r.box:Destroy()
			rigs[e] = nil
		end
		return
	end
	if not r then
		r = assemble(e)
		r.tail = 0
		for _, p in r.puffs do
			r.tail = math.max(r.tail, p[4])
		end
		r.at = -1000
		rigs[e] = r
	end
	local v = e.vfx
	local base = CFrame.new(scene.x + e.p[1], v.y, e.p[2])
	local still = true
	if v.on and string.sub(v.on, 1, 5) == "prop:" then
		local run = moving(scene, v.on)
		if run then
			base += (Lib.moved(run, t))
			still = false
		end
	elseif v.on then
		local actor = actors[v.on]
		if actor then
			local up = actor.stand or 3
			local c = actor.root.CFrame
			base = c + Vector3.new(0, v.y * actor.size - up, 0)
			still = false
		end
	end
	if not still or not r.stood then
		r.stood = true
		base *= CFrame.Angles(0, math.rad(v.yaw), 0)
		for _, p in r.parts do
			p[1].CFrame = base * p[2]
		end
	end
	if not r.box.Parent then
		r.box.Parent = workspace
	end
	local by = t - r.at
	local jump = by < 0 or by > 0.35
	local pace = playing and math.min(workspace:GetAttribute("ReelRate") or 1, 1) or 0
	if r.pace ~= pace then
		r.pace = pace
		for _, p in r.puffs do
			p[1].TimeScale = pace
		end
	end
	local on = t < e.t1
	for _, p in r.puffs do
		local puff, emit, delay, life = p[1], p[2], p[3], p[4]
		if jump then
			puff:Clear()
		end
		if emit then
			local last, n = gone_off(e, delay, t)
			if jump then
				if last and t - last <= life then
					puff:Emit(math.round(emit * e.k))
					age(puff, t - last)
				end
			elseif n > (p.n or 0) then
				puff:Emit(math.round(emit * e.k))
			end
			p.n = n
		else
			if not p.rate then
				p.rate = puff.Rate
				puff.Rate = p.rate * e.k
			end
			puff.Enabled = on
			if jump and on then
				age(puff, math.min(t - e.t0, life))
			end
		end
	end
	local lit = on and (not v.once or v.every > 0 or t - e.t0 < math.min(1, e.t1 - e.t0))
	local last = v.once and lit and gone_off(e, 0, t)
	for _, l in r.lamps do
		l.Enabled = lit
		-- (a flash is brightest at once, and gone in under a second)
		if last and l:IsA("Light") then
			r.glow = r.glow or {}
			r.glow[l] = r.glow[l] or l.Brightness
			l.Brightness = r.glow[l] * math.max(0, 1 - (t - last) / 0.8) ^ 1.5
		end
	end
	r.at = t
end

local function effects(scene, t, focus, playing)
	local shake, flash = 0, 0
	for _, s in scenes do
		for _, e in s.fx do
			local on = s == scene and t >= e.t0 and t <= e.t1
			if e.vfx then
				if s == scene then
					local ok, why = pcall(sparkle, scene, e, t, playing)
					if not ok and not e.wrong then
						e.wrong = true
						warn("Reel: an effect doesn't play: " .. tostring(why))
					end
				elseif rigs[e] then
					rigs[e].box:Destroy()
					rigs[e] = nil
				end
				continue
			end
			local edge = on and math.min(1, (t - e.t0) / 0.3, (e.t1 - t) / 0.3 + 0.01) or 0
			if e.kind == "shake" then
				shake += on and edge * e.k or 0
			elseif e.kind == "flash" then
				flash = math.max(flash, on and (1 - (t - e.t0) / math.max(e.t1 - e.t0, 0.05)) * e.k or 0)
			elseif e.kind == "spotlight" then
				if on or rigs[e] then
					local r = spotlight(e)
					r.box.CFrame = CFrame.new(s.x + e.p[1], 19, e.p[2])
					r.light.Brightness = 4.5 * e.k * edge
				end
			elseif on or rigs[e] then
				local r = weather(e)
				local up = e.kind == "sparkles" and 1 or e.kind == "dust" and 3 or 17
				local at = e.kind == "sparkles" and Vector3.new(s.x + e.p[1], 0, e.p[2]) or Vector3.new(focus.X, 0, focus.Z)
				if not s.outdoors and (e.kind == "rain" or e.kind == "snow" or e.kind == "leaves") then
					at = Vector3.new(s.x + e.p[1], 0, e.p[2])
				elseif on and not s.outdoors and up > 10 then
					up = 11
				end
				r.box.CFrame = CFrame.new(at + Vector3.new(0, up, 0))
				for _, p in ipairs(r) do
					p[1].Rate = on and p[2] * e.k or 0
				end
			end
		end
	end
	return shake, flash
end

-- Camera -------------------------------------------------------------------

local camera = workspace.CurrentCamera
local sight = RaycastParams.new()
sight.FilterType = Enum.RaycastFilterType.Include

local function anchor(scene, aim, t)
	if aim.c then
		for _, a in scene.actors do
			if a.id == aim.c then
				local x, z = Lib.position(a.motion, t)
				local actor = actors[a.id]
				local tall = actor and actor.stand or 3
				local sit, seat = Lib.sitting(a.motion, t)
				local y = tall + ((seat + (actor and actor.sit or 1.5)) - tall) * sit
				local run = moving(scene, nil, aim.c)
				local by = run and Lib.moved(run, t) or Vector3.zero
				return Vector3.new(x + scene.x, y + (actor and actor.high and actor.high * actor.size or 1.35 * tall / 3), z) + by, Lib.facing(a.motion, t)
			end
		end
	end
	local p = aim.p or { 0, 4, 0 }
	local run = aim.m and moving(scene, aim.m)
	local by = run and Lib.moved(run, t) or Vector3.zero
	return Vector3.new(p[1] + scene.x, p[2], p[3]) + by, math.rad(aim.yaw or 180)
end

-- The camera's own way through some stops, smooth through the middle ones.
local function flown(scene, s, t)
	local list = s.path
	local at = math.clamp(t - s.t0, list[1][1], list[#list][1])
	local i = 1
	while i < #list - 1 and at >= list[i + 1][1] do
		i += 1
	end
	local a, b = list[i], list[i + 1]
	local k = (at - a[1]) / math.max(b[1] - a[1], 1e-3)
	local function place(n)
		local p = list[math.clamp(n, 1, #list)]
		return Vector3.new(p[2], p[3], p[4])
	end
	local pos
	if #list == 2 then
		k = Lib.smooth(k)
		pos = place(1):Lerp(place(2), k)
	else
		local p0, p1, p2, p3 = place(i - 1), place(i), place(i + 1), place(i + 2)
		pos = (p1 * 2 + (p2 - p0) * k + (p0 * 2 - p1 * 5 + p2 * 4 - p3) * k * k + (p1 * 3 - p0 - p2 * 3 + p3) * k * k * k) * 0.5
	end
	pos += Vector3.new(scene.x, 0, 0)
	local whom = (anchor(scene, s.a, t))
	local function aim(p)
		return p[7] and Vector3.new(p[7] + scene.x, p[8], p[9]) or whom
	end
	local soft = Lib.smooth(k)
	return pos, aim(a):Lerp(aim(b), soft), a[5] + (b[5] - a[5]) * soft, a[6] + (b[6] - a[6]) * soft
end

local function around(yaw, deg)
	local a = yaw + math.rad(deg)
	return Vector3.new(-math.sin(a), 0, -math.cos(a))
end

-- Also returns how much of the distance asked for the walls leave.
local function framed(scene, s, t, turn)
	local k = Lib.smooth((t - s.t0) / math.max(s.t1 - s.t0, 0.01))
	local shiver = s.hand and Vector3.new(math.noise(t * 0.9, 1), math.noise(t * 1.1, 2), math.noise(t * 0.8, 3)) * 0.22 or Vector3.zero
	if s.path then
		local pos, look, fov, roll = flown(scene, s, t)
		return pos + shiver, look, fov, 1, roll
	end
	local moving = s.kind == "follow" or s.kind == "track"
	local start, yaw = anchor(scene, s.a, s.t0)
	local now, yawNow = anchor(scene, s.a, t)
	-- A held shot stays put and turns its head; close shots go along.
	local base = start
	if moving then
		base, yaw = now, yawNow
	elseif s.dist <= 8 then
		base = now
	end
	local look = now
	local dist, angle, height = s.dist, s.angle + turn + (workspace:GetAttribute("ReelOrbit") or 0), s.height
	dist *= workspace:GetAttribute("ReelZoom") or 1
	-- Wide framings look at the body, not over its head.
	local low = math.clamp((s.dist - 5) / 12, 0, 1) * 1.6
	if s.kind == "push_in" then
		dist *= 1.18 - 0.42 * k
	elseif s.kind == "pull_out" then
		dist *= 0.75 + 0.5 * k
	elseif s.kind == "orbit" then
		angle += -35 + 70 * k
	elseif s.kind == "crane_up" then
		height += s.dist * 0.7 * k
	elseif s.kind == "crane_down" then
		height += s.dist * 0.7 * (1 - k)
	end
	local pos
	if s.kind == "over_shoulder" and s.b then
		local other = anchor(scene, s.b, t)
		local line = (now - other) * Vector3.new(1, 0, 1)
		line = line.Magnitude > 0.1 and line.Unit or Vector3.zAxis
		local side = line:Cross(Vector3.yAxis) * (s.angle < 0 and -1 or 1)
		pos = other - line * 3.6 + side * 1.9 + Vector3.new(0, 0.7 + height, 0)
		low = 0
	elseif s.b and s.kind ~= "pan" then
		-- Both people, side on to the line between them.
		local other = anchor(scene, s.b, t)
		local gap = (other - now) * Vector3.new(1, 0, 1)
		look = now:Lerp(other, 0.5)
		local line = gap.Magnitude > 0.1 and gap.Unit or Vector3.xAxis
		local side = line:Cross(Vector3.yAxis)
		if side:Dot(around(yaw, 0)) < 0 then
			side = -side
		end
		side = CFrame.Angles(0, math.rad(s.angle + turn), 0) * side
		pos = look + side * math.max(dist, gap.Magnitude * 0.95 + 3) + Vector3.new(0, 0.4 + height, 0)
	else
		pos = base + around(yaw, angle) * dist + Vector3.new(0, 0.35 + height, 0)
		if s.kind == "track" then
			pos = base + around(yaw, angle + 90) * dist + Vector3.new(0, 0.2 + height, 0)
		elseif s.kind == "pan" and s.b then
			look = now:Lerp((anchor(scene, s.b, t)), k)
		end
	end
	look -= Vector3.new(0, low, 0)
	-- A tall picture is a narrow one: people need more room in it.
	local view = camera.ViewportSize
	local slim = math.clamp(1.35 / math.max(view.X / math.max(view.Y, 1), 0.3), 1, s.b and s.kind ~= "pan" and 1.9 or 1.45)
	if slim > 1 and (s.b or s.dist > 6) and s.kind ~= "over_shoulder" then
		pos = look + (pos - look) * slim
	end
	pos = Vector3.new(pos.X, math.max(pos.Y, 0.8), pos.Z)
	-- Not through a wall.
	local room = 1
	local set = workspace.Sets:FindFirstChild(scene.set)
	local walls = set and set:FindFirstChild("Walls")
	if walls then
		sight.FilterDescendantsInstances = { walls }
		local hit = workspace:Raycast(look, pos - look, sight)
		if hit then
			room = (hit.Position - look).Magnitude / math.max((pos - look).Magnitude, 0.1)
			pos = look + (hit.Position - look) * 0.94 - (pos - look).Unit * 0.4
		end
	end
	return pos + shiver, look, s.zoom and s.fov + (s.zoom - s.fov) * k or s.fov, room, s.roll or 0
end

-- A shot with a wall in its way swings to the nearest side with room, and
-- keeps to it.
local function view(scene, s, t)
	if not s.turn then
		local best, most = 0, -1
		for _, turn in { 0, 35, -35, 75, -75, 120, -120, 180 } do
			local least = 1
			for _, k in { 0, 0.5, 1 } do
				local _, _, _, room = framed(scene, s, s.t0 + (s.t1 - s.t0) * k, turn)
				least = math.min(least, room)
			end
			if least > most + 0.15 then
				best, most = turn, least
			end
			if most > 0.6 then
				break
			end
		end
		s.turn = best
	end
	return framed(scene, s, t, s.turn)
end

-- Look -----------------------------------------------------------------------

local MOOD = {
	neutral = { 0, 0.05, 0.05, Color3.new(1, 1, 1) },
	warm = { 0.02, 0.06, 0.16, Color3.fromRGB(255, 240, 216) },
	cold = { 0, 0.08, -0.12, Color3.fromRGB(216, 232, 255) },
	sad = { -0.03, 0.04, -0.36, Color3.fromRGB(208, 222, 246) },
	tense = { -0.04, 0.22, -0.18, Color3.fromRGB(240, 226, 214) },
	dream = { 0.06, -0.04, 0.12, Color3.fromRGB(250, 232, 255) },
	night = { -0.02, 0.1, -0.1, Color3.fromRGB(196, 212, 255) },
}

-- Light and sky. Each setting comes as a class, a property and a value
-- (`light.rs`); what a scene changes goes back when the next one comes.
local FRESH = {
	BlurEffect = { Size = 0 },
	SunRaysEffect = { Intensity = 0, Spread = 0.7 },
	DepthOfFieldEffect = { FarIntensity = 0, NearIntensity = 0, FocusDistance = 20, InFocusRadius = 6 },
	BloomEffect = { Intensity = 0 },
	Clouds = { Cover = 0, Density = 0.7 },
}
local function lamp(class)
	if class == "Lighting" then
		return Lighting
	end
	local home = class == "Clouds" and workspace:FindFirstChildOfClass("Terrain") or Lighting
	local x = home:FindFirstChildOfClass(class)
	if not x then
		x = Instance.new(class)
		for k, v in FRESH[class] or {} do
			x[k] = v
		end
		x.Parent = home
	end
	return x
end
local function typed(prop, v)
	if type(v) == "table" and #v == 3 then
		return Color3.fromRGB(v[1], v[2], v[3])
	elseif prop == "SkyboxOrientation" then
		return Vector3.new(0, v, 0)
	end
	return v
end
local usual = {}
local function light(class, prop, v)
	local x = lamp(class)
	local key = class .. "." .. prop
	if usual[key] == nil then
		usual[key] = { x, prop, x[prop] }
	end
	if x[prop] ~= v then
		x[prop] = v
	end
end
local function setting(s)
	if s[2] == "*" then
		for prop, v in s[3] do
			light(s[1], prop, v)
		end
	else
		light(s[1], s[2], typed(s[2], s[3]))
	end
end
local function shine(scene, run, t)
	local at = Lib.moment(run, t)
	run.was = run.was or {}
	for name, list in run.ch do
		local a, b, k = Lib.between(list, at)
		local s = b or a or list[#list][3]
		if not s then
			continue
		end
		local class, prop = s[1], s[2]
		if prop == "*" then
			local now = k >= 0.5 and b or a
			if now then
				setting(now)
			end
			continue
		end
		if run.was[name] == nil then
			run.was[name] = lamp(class)[prop]
		end
		local from = if a then typed(prop, a[3]) else run.was[name]
		local to = if b then typed(prop, b[3]) else run.was[name]
		local v = to
		if type(from) == "number" then
			-- (the hours only go forward: from 18 to 6 is a night)
			if prop == "ClockTime" and to < from then
				to += 24
			end
			v = from + (to - from) * k
			if prop == "ClockTime" then
				v %= 24
			end
		elseif typeof(from) == "Color3" or typeof(from) == "Vector3" then
			v = from:Lerp(to, k)
		elseif k < 1 then
			v = from
		end
		light(class, prop, v)
	end
end

-- Things that move -----------------------------------------------------------

-- How a part is when no track touches it. Whoever else changes it (the film
-- is being edited) changes that.
local rests = setmetatable({}, { __mode = "k" })
local function rest(p)
	local r = rests[p]
	if not r then
		r = { cf = p.CFrame, size = p.Size, color = p.Color, fills = {}, lamps = {} }
		for _, x in p:GetChildren() do
			if x:IsA("SpecialMesh") and x.MeshType == Enum.MeshType.FileMesh then
				r.fills[x] = x.Scale
			elseif x:IsA("Light") then
				r.lamps[x] = x.Brightness
			end
		end
		rests[p] = r
	else
		if r.toCf and p.CFrame ~= r.toCf then
			r.cf = p.CFrame
		end
		if r.toSize and p.Size ~= r.toSize then
			r.size = p.Size
		end
		if r.toColor and p.Color ~= r.toColor then
			r.color = p.Color
		end
	end
	return r
end
local function settle()
	for p, r in rests do
		if p.Parent then
			rest(p)
			if r.toCf then
				p.CFrame = r.cf
			end
			if r.toSize then
				p.Size = r.size
				for x, s in r.fills do
					x.Scale = s
				end
			end
			if r.toColor then
				p.Color = r.color
			end
			for x, b in r.lamps do
				x.Brightness = b
			end
			p.LocalTransparencyModifier = 0
		end
	end
	table.clear(rests)
end

local worn = {}
local function undress()
	for _, w in worn do
		for _, c in w.parts do
			c.copy:Destroy()
		end
	end
	table.clear(worn)
	for _, a in actors do
		table.clear(a.extra)
	end
end

-- An object somebody has goes with them as a copy that is joined to them;
-- the object itself stays where it is, unseen, for whoever edits it.
local rack = Instance.new("Folder")
rack.Name = "ReelWorn"
rack.Parent = workspace
local function carry(scene, h)
	local actor = actors[h.who]
	local from = workspace.Sets:FindFirstChild(h.m)
	if not actor or not from then
		return
	end
	local w = worn[h.m]
	local stale = not w or w.actor ~= actor
	if not stale then
		for _, c in w.parts do
			local p = c.from
			if p.CFrame ~= c.cf or p.Size ~= c.size or p.Color ~= c.color or p.Material ~= c.material or p.MaterialVariant ~= c.variant then
				stale = true
				break
			end
		end
	end
	if stale then
		if w then
			for _, c in w.parts do
				c.copy:Destroy()
			end
		end
		w = { actor = actor, parts = {} }
		worn[h.m] = w
		table.clear(actor.extra)
		local limb, on = Lib.hold(actor.model, h.hold)
		if not limb then
			return
		end
		local org = Lib.origin(h.o, scene.x)
		w.base = on * Lib.origin(h.o, 0)
		local most = 0.1
		for _, p in from:GetDescendants() do
			if p:IsA("BasePart") then
				most = math.max(most, org:ToObjectSpace(p.CFrame).Position.Magnitude)
			end
		end
		for _, p in from:GetDescendants() do
			if p:IsA("BasePart") then
				p.LocalTransparencyModifier = 1
				local c = p:Clone()
				for _, x in c:GetDescendants() do
					if x:IsA("JointInstance") or x:IsA("WeldConstraint") or x:IsA("Constraint") then
						x:Destroy()
					end
				end
				c.LocalTransparencyModifier = 0
				for _, x in c:GetChildren() do
					if x:GetAttribute("on") ~= nil then
						x.Enabled = x:GetAttribute("on")
					end
				end
				for _, x in p:GetChildren() do
					if x:IsA("Light") or x:IsA("SurfaceGui") then
						x.Enabled = false
					end
				end
				local rel = org:ToObjectSpace(p.CFrame)
				local weld = Lib.wear(c, limb, w.base, rel)
				c.Parent = rack
				table.insert(w.parts, { from = p, copy = c, weld = weld, rel = rel, deep = rel.Position.Magnitude / most, cf = p.CFrame, size = p.Size, color = p.Color, material = p.Material, variant = p.MaterialVariant })
			end
		end
	end
	w.sway = h.sway or 0
end

-- Puts one part where its track has it: `org` is the thing's origin, and
-- `join` its weld when somebody has it.
local function place(p, r, rel, org, by, spin, size, pivot, weld)
	local at = org * CFrame.new(pivot) * spin
	local moved = CFrame.new((rel.Position - pivot) * size) * (rel - rel.Position)
	if weld then
		weld.C0, weld.C1 = at + by, moved:Inverse()
	else
		p.CFrame = at * moved + by
		r.toCf = p.CFrame
	end
	if size ~= Vector3.one or r.toSize then
		local more = Lib.grown(rel, size)
		p.Size = r.size * more
		r.toSize = p.Size
		for x, s in r.fills do
			x.Scale = s * more
		end
	end
end

local function act(scene, run, t)
	local model = workspace.Sets:FindFirstChild(run.m)
	if not model or held and held.model == run.m then
		return
	end
	local at = Lib.moment(run, t)
	local by, spin, size = Lib.moved(run, t)
	local pivot = Vector3.new(run.pv[1], run.pv[2], run.pv[3])
	local w = worn[run.m]
	if not run.parts then
		run.parts = {}
		if w then
			for _, c in w.parts do
				if not run.k or c.from:GetAttribute("k") == run.k then
					table.insert(run.parts, c)
				end
			end
		else
			for _, p in model:GetDescendants() do
				if p:IsA("BasePart") and (not run.k or p:GetAttribute("k") == run.k) then
					table.insert(run.parts, { copy = p })
				end
			end
		end
	end
	local org = run.o and (w and w.base or Lib.origin(run.o, scene.x))
	local shifts = run.ch.by or run.ch.turn or run.ch.scale
	local fade, glow = Lib.number(run, "fade", at, 0), Lib.number(run, "glow", at, 1)
	for _, c in run.parts do
		local p = c.copy
		if not p.Parent then
			run.parts = nil
			return
		end
		local r = rest(p)
		if shifts then
			if w then
				local base = org or w.base * c.rel
				place(p, r, org and c.rel or CFrame.new(), base, by, spin, size, pivot, c.weld)
			else
				place(p, r, org and org:ToObjectSpace(r.cf) or CFrame.new(), org or r.cf, by, spin, size, pivot)
			end
		end
		if run.ch.color then
			local a, b, k = Lib.between(run.ch.color, at)
			local from = a and Color3.fromRGB(a[1], a[2], a[3]) or r.color
			p.Color = from:Lerp(b and Color3.fromRGB(b[1], b[2], b[3]) or r.color, k)
			r.toColor = p.Color
		end
		if run.ch.fade then
			p.LocalTransparencyModifier = fade
		end
		for x, b in r.lamps do
			x.Brightness = b * glow * (1 - fade)
		end
	end
end

local shown = nil
local function enter(scene)
	shown = scene
	settle()
	undress()
	for _, r in scene.tracks or {} do
		r.parts, r.was = nil, nil
	end
	for _, u in usual do
		u[1][u[2]] = u[3]
	end
	for _, a in actors do
		a.root.CFrame = CFrame.new(0, 3000, 0)
	end
	for _, m in workspace.Sets:GetChildren() do
		local prop = string.match(m.Name, "^prop:([^:]+):")
		if prop then
			local here = prop == scene.id
			for _, p in m:GetDescendants() do
				if p:IsA("BasePart") then
					p.LocalTransparencyModifier = here and 0 or 1
				elseif p:IsA("Light") or p:IsA("SurfaceGui") or p:IsA("ParticleEmitter") or p:IsA("Beam") or p:IsA("Fire") or p:IsA("Smoke") or p:IsA("Sparkles") then
					if p:GetAttribute("on") == nil then
						p:SetAttribute("on", p.Enabled)
					end
					p.Enabled = here and p:GetAttribute("on")
				end
			end
		end
	end
	Lighting.ClockTime = scene.clock
	local dark = scene.clock < 6.3 or scene.clock > 18.6
	Lighting.Brightness = dark and 1 or scene.outdoors and 2.4 or 1.8
	if scene.outdoors then
		Lighting.Ambient = dark and Color3.fromRGB(52, 58, 84) or Color3.fromRGB(92, 92, 98)
		Lighting.OutdoorAmbient = dark and Color3.fromRGB(66, 74, 108) or Color3.fromRGB(136, 138, 146)
	else
		Lighting.Ambient = dark and Color3.fromRGB(74, 74, 92) or Color3.fromRGB(112, 109, 104)
		Lighting.OutdoorAmbient = dark and Color3.fromRGB(66, 74, 108) or Color3.fromRGB(122, 122, 126)
	end
	local g = Lighting:FindFirstChild("Grade")
	if g then
		local m = MOOD[scene.mood] or MOOD.neutral
		g.Brightness, g.Contrast, g.Saturation, g.TintColor = m[1], m[2], m[3], m[4]
	end
	for _, s in scene.light or {} do
		setting(s)
	end
end

-- What a shot is about is sharp when a scene blurs the rest, unless it says
-- where to focus.
local function focus(scene, far)
	local l = scene.light or {}
	local auto = l.blur_far or l.blur_near
	local fixed = l.focus
	for _, r in scene.tracks or {} do
		auto = auto or r.ch.blur_far or r.ch.blur_near
		fixed = fixed or r.ch.focus
	end
	if auto and not fixed then
		light("DepthOfFieldEffect", "FocusDistance", far)
		if not l.focus_range then
			light("DepthOfFieldEffect", "InFocusRadius", math.max(3, far * 0.25))
		end
	end
end

local function overlay(scene, t, flash)
	local line = nil
	for _, l in scene.says do
		if t >= l.t0 and t < l.t1 then
			line = l
		end
	end
	-- Sized for the picture's shorter side; higher up in a tall one, clear
	-- of what phones put over the bottom of it.
	local size = camera.ViewportSize
	limit.MaxTextSize = math.max(12, math.round(math.min(size.X, size.Y) * 0.05))
	local tall = size.Y > size.X * 1.1
	words.Position = UDim2.fromScale(tall and 0.08 or 0.14, tall and 0.74 or 0.84)
	words.Size = UDim2.fromScale(tall and 0.84 or 0.72, tall and 0.1 or 0.085)
	speaker.Position = UDim2.fromScale(0.2, tall and 0.705 or 0.795)
	speaker.Size = UDim2.fromScale(0.6, tall and 0.028 or 0.042)
	words.Text = line and line.text or ""
	speaker.Text = line and line.who or ""
	-- transitions
	local k, how = 0, "fade"
	if scene.cut > 0 then
		if t < scene.cut and scene.enter ~= "cut" then
			k, how = 1 - t / scene.cut, scene.enter
		elseif t > scene.dur - scene.cut and scene.exit ~= "cut" then
			k, how = 1 - (scene.dur - t) / scene.cut, scene.exit
		end
	end
	k = math.clamp(k, 0, 1)
	curtain.BackgroundColor3 = (how == "white" or flash > k) and Color3.new(1, 1, 1) or Color3.new(0, 0, 0)
	if how == "wipe" then
		curtain.Size = UDim2.fromScale(k, 1)
		curtain.BackgroundTransparency = 0
		curtain.Position = UDim2.fromScale(t < scene.cut and 1 - k or 0, 0)
	else
		curtain.Size = UDim2.fromScale(1, 1)
		curtain.Position = UDim2.fromScale(0, 0)
		curtain.BackgroundTransparency = 1 - math.max(k, math.clamp(flash, 0, 1))
	end
	-- the film's title over the first seconds
	local film = reel:FindFirstChild("Title")
	local first = scene == scenes[1] and film and film.Value ~= ""
	local a = first and math.clamp(math.min((t - 0.4) / 0.6, (3.2 - t) / 0.6), 0, 1) or 0
	title.Text = first and film.Value or ""
	title.TextTransparency = 1 - a
	title.TextStrokeTransparency = 1 - a * 0.6
end

-- Clock ----------------------------------------------------------------------

local time = 0
if workspace:GetAttribute("ReelPlaying") == nil then
	workspace:SetAttribute("ReelPlaying", true)
end

-- Changes while the film is made ----------------------------------------------

-- Holds a thing somewhere else until it is put down: `ReelNudge()` lets go.
-- Otherwise studs to move it, degrees around a point, studs its own sides
-- are longer, and times its size.
function shared.ReelNudge(model, part, x, y, z, yaw, px, py, pz, gx, gy, gz, times)
	if not model then
		for p, was in held and held.parts or {} do
			p.Size = was.size
			p.CFrame = was.at
		end
		held = nil
		return
	end
	local d = Vector3.new(x, y, z)
	if model == "" then
		held = { who = part, by = d, yaw = yaw }
		return
	end
	local key = model .. "|" .. part
	if not held or held.key ~= key then
		held = { key = key, model = model, parts = {} }
		local m = workspace.Sets:FindFirstChild(model)
		-- (what a track has moved is held where it belongs)
		for _, p in m and m:GetDescendants() or {} do
			if p:IsA("BasePart") and rests[p] then
				local r = rest(p)
				p.CFrame, p.Size = r.cf, r.size
				r.toCf, r.toSize = nil, nil
			end
		end
		for _, p in m and m:GetDescendants() or {} do
			if p:IsA("BasePart") and (part == "" or p:GetAttribute("k") == part) then
				held.parts[p] = { at = p.CFrame, size = p.Size }
			end
		end
	end
	local pivot = CFrame.new(px, py, pz)
	local to = CFrame.new(px + x, py + y, pz + z) * CFrame.Angles(0, math.rad(yaw), 0)
	local grow = Vector3.new(gx, gy, gz)
	for p, was in held.parts do
		local rel = pivot:ToObjectSpace(was.at)
		p.Size = (was.size + grow) * times
		p.CFrame = to * (rel - rel.Position + rel.Position * times)
	end
end

local fresh = 0
workspace.Sets.DescendantAdded:Connect(function()
	shown = nil
end)

-- The film as it is now, from `live.rs`; a scene given as `same` hasn't
-- changed.
-- Since which change somebody has to have been built.
local due = {}
function shared.ReelApply(text)
	local job = Http:JSONDecode(text)
	for _, id in job.rebuilt do
		due[id] = job.n
	end
	for id, c in job.clips do
		clips[id] = c
	end
	local service = game:GetService("MaterialService")
	for _, s in job.stuff do
		local old = service:FindFirstChild(s.id)
		if old then
			old:Destroy()
		end
		local m = Instance.new("MaterialVariant")
		m.Name = s.id
		m.BaseMaterial = Enum.Material.Plastic
		m.StudsPerTile = s.studs
		m.ColorMap = s.color or ""
		m.NormalMap = s.normal or ""
		m.RoughnessMap = s.rough or ""
		m.Parent = service
	end
	reel.Title.Value = job.title
	local old, new = {}, {}
	for _, s in scenes do
		old[s.id] = s
	end
	for i, s in job.scenes do
		local was = s.same and old[s.same]
		if was then
			was.t0 = s.t0
			old[s.same] = nil
			new[i] = was
		else
			for _, a in s.actors do
				Lib.prepare(a.motion)
			end
			orchestra(s)
			new[i] = s
		end
	end
	for _, s in old do
		for _, c in s.sfx do
			c.sound:Destroy()
		end
		for _, e in s.fx do
			if rigs[e] then
				rigs[e].box:Destroy()
				rigs[e] = nil
			end
		end
	end
	scenes = new
	total = 0
	for _, s in scenes do
		total = math.max(total, s.t0 + s.dur)
	end
	time = math.min(time, total)
	workspace:SetAttribute("ReelLength", total)
	shown, held = nil, nil
	fresh = job.n
	-- Shown in full once everybody is here and can move.
	task.spawn(function()
		local late = os.clock() + 45
		for _, s in scenes do
			for _, a in s.actors do
				while (not actors[a.id] or (actors[a.id].model:GetAttribute("ReelN") or 0) < (due[a.id] or 0)) and os.clock() < late and fresh == job.n do
					task.wait(0.05)
				end
				for _, c in a.clips do
					if actors[a.id] and fresh == job.n then
						local ok, t = pcall(track, actors[a.id], c)
						while ok and t.Length == 0 and os.clock() < late and fresh == job.n do
							task.wait(0.05)
						end
					end
				end
			end
		end
		if fresh == job.n then
			workspace:SetAttribute("ReelVersion", job.n)
		end
	end)
end

local function show(t, playing)
	roster()
	local scene = scenes[#scenes]
	for _, s in scenes do
		if t < s.t0 + s.dur then
			scene = s
			break
		end
	end
	if not scene then
		-- (nothing has been written yet)
		gui.Enabled = false
		return
	end
	if not scene then
		return
	end
	if scene ~= shown then
		enter(scene)
	end
	local lt = math.clamp(t - scene.t0, 0, scene.dur)
	for _, a in scene.actors do
		local actor = actors[a.id]
		if actor then
			pose(actor, a, lt, scene.x, moving(scene, nil, a.id))
		end
	end
	for _, h in scene.held or {} do
		carry(scene, h)
		local w = worn[h.m]
		if w then
			local moved = moving(scene, h.m)
			for _, c in moved and {} or w.parts do
				if w.sway > 0 and not c.swings and w.actor then
					c.swings = true
					table.insert(w.actor.extra, { c.weld, w.base, w.sway, c.deep })
				end
			end
		end
	end
	for _, r in scene.tracks or {} do
		if r.m then
			act(scene, r, lt)
		elseif not r.who then
			shine(scene, r, lt)
		end
	end
	local shot = scene.cams[1]
	for _, c in scene.cams do
		if lt >= c.t0 then
			shot = c
		end
	end
	local pos, look, fov = Vector3.new(scene.x + 10, 8, 20), Vector3.new(scene.x, 3, 0), 50
	local roll, _ = 0, nil
	if shot then
		pos, look, fov, _, roll = view(scene, shot, lt)
	end
	local free = workspace:GetAttribute("ReelCam")
	if free then
		local n = string.split(free, " ")
		pos = Vector3.new(tonumber(n[1]), tonumber(n[2]), tonumber(n[3]))
		look = Vector3.new(tonumber(n[4]), tonumber(n[5]), tonumber(n[6]))
		fov = tonumber(n[7])
		roll = 0
	end
	gui.Enabled = not free
	local shake, flash = effects(scene, lt, look, playing)
	if shake > 0 and not free then
		pos += Vector3.new(math.noise(lt * 14, 1), math.noise(lt * 14, 5), math.noise(lt * 14, 9)) * 0.7 * shake
	end
	-- Someone the camera brushes past isn't in the picture, unless the shot
	-- is about them.
	for _, a in scene.actors do
		local actor = actors[a.id]
		local wanted = shot and (shot.a.c == a.id or shot.b and shot.b.c == a.id)
		if actor and actor.head then
			local near = not free and not wanted and (actor.head.Position - pos).Magnitude < 5
			local hidden = near and 1 or actor.fade or 0
			if hidden ~= actor.hidden then
				actor.hidden = hidden
				for _, p in actor.parts do
					p.LocalTransparencyModifier = hidden
				end
				for _, w in worn do
					for _, c in w.actor == actor and w.parts or {} do
						c.copy.LocalTransparencyModifier = hidden
					end
				end
			end
		end
	end
	camera.CameraType = Enum.CameraType.Scriptable
	camera.FieldOfView = fov
	-- (straight up or down has no side that is up)
	local down = (look - pos) * Vector3.new(1, 0, 1)
	camera.CFrame = CFrame.lookAt(pos, look, down.Magnitude < 0.01 and Vector3.zAxis or Vector3.yAxis) * CFrame.Angles(0, 0, -math.rad(roll))
	focus(scene, (look - pos).Magnitude)
	camera.Focus = CFrame.new(look)
	overlay(scene, lt, flash)
	sounds(scene, lt, playing)
	workspace:SetAttribute("ReelScene", scene.id)
end

show(0, false)
workspace:SetAttribute("ReelTime", 0)
workspace:SetAttribute("ReelReady", true)

RunService:BindToRenderStep("Reel", Enum.RenderPriority.Last.Value, function(dt)
	local playing = workspace:GetAttribute("ReelPlaying") == true
	local seek = workspace:GetAttribute("ReelSeek")
	if seek then
		time = math.clamp(seek, 0, total)
		workspace:SetAttribute("ReelSeek", nil)
		for _, s in scenes do
			for _, c in s.sfx do
				if c.on then
					c.on = false
					c.sound:Stop()
				end
			end
		end
	elseif playing then
		time += dt * (workspace:GetAttribute("ReelRate") or 1)
		if total == 0 then
			time = 0
		elseif time >= total and workspace:GetAttribute("ReelLoop") then
			time = total
		elseif time >= total then
			time = total
			playing = false
			workspace:SetAttribute("ReelPlaying", false)
		end
	end
	local ok, e = pcall(show, time, playing)
	if not ok and workspace:GetAttribute("ReelError") ~= tostring(e) then
		workspace:SetAttribute("ReelError", tostring(e))
		warn("Reel: " .. tostring(e))
	end
	workspace:SetAttribute("ReelTime", time)
end)
