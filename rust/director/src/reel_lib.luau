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

return M
