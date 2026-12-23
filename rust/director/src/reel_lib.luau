-- The film as a function of time: where everyone is, which way they look,
-- where the camera is. No state, so any moment can be shown at any time.
local M = {}

local function smooth(k)
	k = math.clamp(k, 0, 1)
	return k * k * (3 - 2 * k)
end
M.smooth = smooth

-- Distance along a walk after `t` seconds: a quick start and stop, an even
-- pace between.
function M.progress(seg, t)
	local d = seg.t1 - seg.t0
	local k = math.clamp((t - seg.t0) / math.max(d, 1e-3), 0, 1)
	local e = math.min(0.25, 0.35 / math.max(d, 0.35)) -- share spent speeding up
	local v = 1 / (1 - e)
	if k < e then
		return v * k * k / (2 * e)
	elseif k > 1 - e then
		return 1 - v * (1 - k) * (1 - k) / (2 * e)
	end
	return v * (k - e / 2)
end

function M.prepare(motion)
	for _, s in motion.segs do
		s.len = 0
		for i = 2, #s.pts do
			local a, b = s.pts[i - 1], s.pts[i]
			s.len += math.sqrt((b[1] - a[1]) ^ 2 + (b[2] - a[2]) ^ 2)
		end
	end
end

local function along(seg, dist)
	for i = 2, #seg.pts do
		local a, b = seg.pts[i - 1], seg.pts[i]
		local d = math.sqrt((b[1] - a[1]) ^ 2 + (b[2] - a[2]) ^ 2)
		if dist <= d or i == #seg.pts then
			local k = d > 0 and math.clamp(dist / d, 0, 1) or 0
			return a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a, b
		end
		dist -= d
	end
	local p = seg.pts[1]
	return p[1], p[2], p, p
end

local function current(motion, t)
	local seg = nil
	for _, s in motion.segs do
		if t >= s.t0 then
			seg = s
		end
	end
	return seg
end

function M.position(motion, t)
	local seg = current(motion, t)
	if not seg then
		return motion.at[1], motion.at[2]
	end
	local x, z = along(seg, seg.len * M.progress(seg, t))
	return x, z
end

-- Studs walked in the current walk, to keep feet from sliding.
function M.walked(motion, t)
	local seg = current(motion, t)
	return seg and seg.len * M.progress(seg, t) or 0
end

local function heading(motion, t)
	local seg = current(motion, t)
	if seg and t < seg.t1 then
		local _, _, a, b = along(seg, math.max(seg.len * M.progress(seg, t), 0.01))
		local dx, dz = b[1] - a[1], b[2] - a[2]
		if dx * dx + dz * dz > 1e-4 then
			return math.atan2(-dx, -dz)
		end
	end
	local yaw = 180
	for _, y in motion.yaws do
		if y[1] <= t + 1e-3 then
			yaw = y[2]
		end
	end
	return math.rad(yaw)
end

-- Facing in radians, turned smoothly by averaging a quarter second each way.
function M.facing(motion, t)
	local sx, sz = 0, 0
	for i = -4, 4 do
		local h = heading(motion, math.max(0, t + i * 0.06))
		-- (a hair more weight ahead settles an exact about-turn)
		local w = 1 + i * 0.02
		sx += math.sin(h) * w
		sz += math.cos(h) * w
	end
	if sx * sx + sz * sz < 1e-3 then
		return heading(motion, t)
	end
	return math.atan2(sx, sz)
end

-- 0 standing to 1 seated, and the seat's height.
function M.sitting(motion, t)
	for _, s in motion.seats do
		if t >= s[1] - 0.1 and t <= s[2] + 0.35 then
			local k = 1
			if s[1] > 0 then
				k = smooth((t - s[1] + 0.1) / 0.45)
			end
			return math.min(k, 1 - smooth((t - s[2]) / 0.35)), s[3]
		end
	end
	return 0, 0
end

-- How strongly a clip plays, and which moment of it.
function M.clip(c, motion, t, length)
	if t < c.t0 or t > c.t1 then
		return 0, 0
	end
	local w = c.w
	if c.fi > 0 then
		w *= smooth((t - c.t0) / c.fi)
	end
	if c.fo > 0 then
		w *= smooth((c.t1 - t) / c.fo)
	end
	local at = (t - c.t0) * c.speed
	if c.stride then
		at = M.walked(motion, t) / c.stride * c.speed
	end
	if length > 0 then
		at = c.loop and at % length or math.min(at, length - 0.02)
	end
	return w, math.max(at, 0)
end

-- Keyframes ----------------------------------------------------------------

local EASES = {
	linear = function(k)
		return k
	end,
	["in"] = function(k)
		return k * k * k
	end,
	out = function(k)
		return 1 - (1 - k) ^ 3
	end,
	snap = function(k)
		return k >= 1 and 1 or 0
	end,
	bounce = function(k)
		if k < 1 / 2.75 then
			return 7.5625 * k * k
		elseif k < 2 / 2.75 then
			return 7.5625 * (k - 1.5 / 2.75) ^ 2 + 0.75
		elseif k < 2.5 / 2.75 then
			return 7.5625 * (k - 2.25 / 2.75) ^ 2 + 0.9375
		end
		return 7.5625 * (k - 2.625 / 2.75) ^ 2 + 0.984375
	end,
	elastic = function(k)
		if k <= 0 or k >= 1 then
			return k
		end
		return 2 ^ (-10 * k) * math.sin((k * 10 - 0.75) * 2 * math.pi / 3) + 1
	end,
}

-- The moment of a track's own time that is on at `t`.
function M.moment(run, t)
	local at = t - run.t0
	if at > 0 and run.len > 0 then
		if run.rep == "loop" then
			at = at % run.len
		elseif run.rep == "swing" then
			at = at % (2 * run.len)
			at = at > run.len and 2 * run.len - at or at
		end
	end
	return math.max(at, 0)
end

-- The two values a channel is between, and how far along.
function M.between(list, at)
	local n = #list
	for i = n, 1, -1 do
		local a = list[i]
		if at >= a[1] then
			local b = list[i + 1]
			if not b then
				return a[3], a[3], 0
			end
			local k = (at - a[1]) / math.max(b[1] - a[1], 1e-4)
			return a[3], b[3], (EASES[b[2]] or smooth)(k)
		end
	end
	return list[1][3], list[1][3], 0
end

local function vector(run, name, at, other)
	local list = run.ch[name]
	if not list then
		return other
	end
	local a, b, k = M.between(list, at)
	return Vector3.new(a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a[3] + (b[3] - a[3]) * k)
end

function M.number(run, name, at, other)
	local list = run.ch[name]
	if not list then
		return other
	end
	local a, b, k = M.between(list, at)
	return a + (b - a) * k
end

function M.angles(x, y, z)
	return CFrame.Angles(0, math.rad(y), 0) * CFrame.Angles(math.rad(x), 0, 0) * CFrame.Angles(0, 0, math.rad(z))
end

-- Where a track has taken its thing by `t`: studs, a turn, times its size.
function M.moved(run, t)
	local at = M.moment(run, t)
	local turn = vector(run, "turn", at, Vector3.zero)
	return vector(run, "by", at, Vector3.zero), M.angles(turn.X, turn.Y, turn.Z), vector(run, "scale", at, Vector3.one)
end

-- A place given as x, y, z, yaw, tilt, tilt.
function M.origin(o, x)
	return CFrame.new(o[1] + x, o[2], o[3]) * M.angles(o[5], o[4], o[6])
end

-- How much longer the sides of a part get that is turned by `rel` in
-- something that grows by `k` (as in `sets::grown`).
function M.grown(rel, k)
	return Vector3.new((rel.RightVector * k).Magnitude, (rel.UpVector * k).Magnitude, (rel.LookVector * k).Magnitude)
end

-- Bodies -------------------------------------------------------------------

-- The part of a body that holds something, and where on it
-- (`avatar::HOLDS`).
function M.hold(model, name)
	local r6 = model:FindFirstChild("Torso")
	local function limb(r15, old)
		return model:FindFirstChild(r15) or model:FindFirstChild(old)
	end
	local torso = limb("UpperTorso", "Torso")
	local low = limb("LowerTorso", "Torso")
	local function at(p, x, y, z)
		if not p then
			return nil, CFrame.new()
		end
		return p, CFrame.new(p.Size.X * x, p.Size.Y * y, p.Size.Z * z)
	end
	if name == "right_hand" or name == "left_hand" then
		local side = name == "right_hand" and "Right" or "Left"
		return at(limb(side .. "Hand", side .. " Arm"), 0, r6 and -0.5 or -0.3, 0)
	elseif name == "head" then
		return at(model:FindFirstChild("Head"), 0, 0, 0)
	elseif name == "hat" then
		return at(model:FindFirstChild("Head"), 0, 0.5, 0)
	elseif name == "face" then
		-- (an R6 head is drawn narrower than its part is)
		return at(model:FindFirstChild("Head"), 0, 0, r6 and -0.6 or -0.5)
	elseif name == "neck" then
		return at(torso, 0, 0.5, 0)
	elseif name == "front" then
		return at(torso, 0, 0.1, -0.5)
	elseif name == "back" then
		return at(torso, 0, 0.1, 0.5)
	elseif name == "left_shoulder" then
		return at(torso, -0.42, 0.5, 0)
	elseif name == "right_shoulder" then
		return at(torso, 0.42, 0.5, 0)
	elseif name == "waist" then
		return at(low, 0, r6 and -0.42 or 0, 0)
	elseif name == "waist_front" then
		return at(low, 0, r6 and -0.42 or 0, -0.5)
	elseif name == "waist_back" then
		return at(low, 0, r6 and -0.42 or 0, 0.5)
	elseif name == "left_foot" then
		return at(limb("LeftFoot", "Left Leg"), 0, -0.5, 0)
	elseif name == "right_foot" then
		return at(limb("RightFoot", "Right Leg"), 0, -0.5, 0)
	end
	return model:FindFirstChild("HumanoidRootPart"), CFrame.new()
end

-- Joins a part to a body: `base` is the thing's origin on the limb, `rel`
-- the part from there.
function M.wear(part, limb, base, rel, sway, deep)
	part.Anchored = false
	part.CanCollide, part.CanQuery, part.CanTouch = false, false, false
	part.Massless = true
	local w = Instance.new("Weld")
	w.Name = "ReelWeld"
	w.Part0, w.Part1 = limb, part
	w.C0, w.C1 = base, rel:Inverse()
	if sway and sway > 0 then
		w:SetAttribute("sway", sway)
		w:SetAttribute("deep", deep)
	end
	part.CFrame = limb.CFrame * base * rel
	w.Parent = part
	return w
end

-- How far cloth has swung out, for a part `deep` (0 to 1) down it, when its
-- wearer goes at `speed`.
function M.flutter(t, speed, sway, deep)
	local fast = math.clamp(speed / 15, 0, 1)
	local lift = 58 * fast * deep ^ 0.6
	local wave = (2.2 + 5 * fast) * deep * math.sin(t * (1.8 + 7 * fast) - deep * 3.2)
	local side = (1.6 + 2 * fast) * deep * math.sin(t * (1.3 + 3 * fast) + 1 - deep * 2)
	return CFrame.Angles(math.rad(-(lift + wave + 2 * deep) * sway), 0, math.rad(side * sway))
end

return M
