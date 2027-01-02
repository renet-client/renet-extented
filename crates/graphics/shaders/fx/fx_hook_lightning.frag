#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Tip crackling arcs): gParams[0]=(time, charge, fade, arcs_enabled), gParams[1]=(jitter, quad_ratio, scale, 0.0)
// Mode 1 (Sharp zigzag bolt):  gParams[0]=(u_hook, u_tee, dist_px, half_w_px), gParams[1]=(time, jitter, forks, 1.0), gParams[2]=(scale, seed_cid, 0, 0)
#ifdef RENET_OPENGL
struct SFxFragPush {
	vec4 gParams[4];
};
uniform SFxFragPush gFx;
#else
layout(push_constant) uniform SFxFragPush {
	layout(offset = 32) vec4 gParams[4];
} gFx;
#endif

#ifdef RENET_OPENGL
out vec4 FragClr;
#else
layout(location = 0) out vec4 FragClr;
#endif

const float PI = 3.14159265359;
const float TAU = 6.28318530718;

float hash11(float x)
{
	return fract(sin(x * 127.1 + 311.7) * 43758.5453123);
}

float sdSegment(vec2 p, vec2 a, vec2 b)
{
	vec2 pa = p - a;
	vec2 ba = b - a;
	float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
	return length(pa - ba * h);
}

// Strict piecewise-linear jagged displacement (angular sharp corners, zero curve smoothing)
float boltVertexY(float idx, float numSegs, float seed, float amp)
{
	if(idx <= 0.0 || idx >= numSegs)
		return 0.0;
	float u = idx / numSegs;
	float env = sin(clamp(u, 0.0, 1.0) * PI);
	float j1 = hash11(idx * 17.3 + seed) * 2.0 - 1.0;
	float j2 = (hash11(floor(idx * 0.5) * 31.7 + seed * 1.9) * 2.0 - 1.0) * 0.65;
	return (j1 * 0.62 + j2 * 0.38) * amp * env;
}

float boltPolylineDist(vec2 p, float dist, float segLen, float seed, float amp)
{
	float numSegs = max(ceil(dist / segLen), 2.0);
	float curIdx = clamp(floor(p.x / segLen), 0.0, numSegs - 1.0);
	float d = 1e5;
	for(int k = -1; k <= 1; ++k)
	{
		float i0 = curIdx + float(k);
		if(i0 < 0.0 || i0 >= numSegs)
			continue;
		float i1 = i0 + 1.0;
		vec2 a = vec2(min(i0 * segLen, dist), boltVertexY(i0, numSegs, seed, amp));
		vec2 b = vec2(min(i1 * segLen, dist), boltVertexY(i1, numSegs, seed, amp));
		d = min(d, sdSegment(p, a, b));
	}
	return d;
}

void main()
{
	float mode = gFx.gParams[1].w;
	vec3 col = vertColor.rgb;
	vec3 hot = mix(col, vec3(1.0), 0.78);

	if(mode < 0.5)
	{
		float time = gFx.gParams[0].x;
		float charge = gFx.gParams[0].y;
		float fade = gFx.gParams[0].z;
		bool arcsOn = gFx.gParams[0].w > 0.5;
		float jitter = max(gFx.gParams[1].x, 0.25);
		float quadRatio = max(gFx.gParams[1].y, 1.5);
		float stepSeed = floor(time * 24.0) * 19.3;

		vec2 p = (texCoord - 0.5) * 2.0 * quadRatio;
		float r = length(p);
		float aa = max(fwidth(r), 0.015);
		float edgeFade = smoothstep(quadRatio, quadRatio * 0.55, r);

		float flick = 0.78 + 0.22 * hash11(stepSeed * 0.7);
		float core = exp(-r * r * 26.0) * 0.96 * flick;
		float corona = exp(-r * 3.2) * 0.28 * flick;

		vec3 rgb = hot * core + col * corona;
		float energy = core + corona * 0.48;

		// 5 sharp piecewise-linear radial crackling lightning arcs
		int arcCount = arcsOn ? 5 : 2;
		for(int a = 0; a < 5; ++a)
		{
			if(a >= arcCount)
				break;
			float baseAng = hash11(stepSeed + float(a) * 11.7) * TAU;
			float arcLen = mix(0.60, 1.25, charge) * (0.68 + 0.32 * hash11(stepSeed + float(a) * 3.1));
			vec2 dir = vec2(cos(baseAng), sin(baseAng));
			vec2 perp = vec2(-dir.y, dir.x);
			vec2 prevPt = dir * 0.08;
			float minD = 1e5;
			for(int s = 1; s <= 4; ++s)
			{
				float fs = float(s) / 4.0;
				float off = (s == 4) ? 0.0 : (hash11(stepSeed + float(a) * 23.0 + float(s) * 7.1) * 2.0 - 1.0) * 0.16 * jitter;
				vec2 curPt = dir * mix(0.08, arcLen, fs) + perp * off;
				minD = min(minD, sdSegment(p, prevPt, curPt));
				prevPt = curPt;
			}
			float line = smoothstep(0.028 + aa, 0.004, minD);
			float halo = exp(-minD * 24.0) * 0.42;
			rgb += hot * line * 1.1 + col * halo;
			energy += line + halo * 0.55;
		}

		float outA = clamp(energy * fade * edgeFade * vertColor.a, 0.0, 1.0);
		vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, outA);
		return;
	}

	float uHook = gFx.gParams[0].x;
	float uTee = gFx.gParams[0].y;
	float dist = max(gFx.gParams[0].z, 1.0);
	float halfW = max(gFx.gParams[0].w, 1.0);
	float totalLen = dist / max(uTee - uHook, 1e-4);

	float time = gFx.gParams[1].x;
	float jitter = max(gFx.gParams[1].y, 0.25);
	int forks = int(clamp(gFx.gParams[1].z, 0.0, 6.0));
	float scale = max(gFx.gParams[2].x, 0.25);
	float cid = gFx.gParams[2].y;
	float stepSeed = floor(time * 24.0) * 97.0 + cid * 131.0;

	vec2 p = vec2((texCoord.x - uHook) * totalLen, (texCoord.y - 0.5) * 2.0 * halfW);
	float aa = max(length(fwidth(p)), 0.65);
	float edgeY = smoothstep(halfW, halfW * 0.62, abs(p.y));

	vec3 rgb = vec3(0.0);
	float energy = 0.0;

	if(p.x >= -2.0 * scale && p.x <= dist + 2.0 * scale)
	{
		float segLen = clamp(15.0 * scale, 9.0, 26.0);
		float amp = 11.5 * scale * jitter;
		float dMain = boltPolylineDist(p, dist, segLen, stepSeed, amp);
		float coreLine = smoothstep(1.15 * scale + aa, 0.1 * scale, dMain);
		float electricRim = exp(-dMain / (2.3 * scale)) * 0.62;
		rgb += hot * coreLine + col * electricRim;
		energy += coreLine + electricRim * 0.68;

		// Secondary finer parallel jagged filament
		float dSub = boltPolylineDist(p, dist, segLen * 0.72, stepSeed + 41.3, amp * 1.15);
		float subLine = smoothstep(0.65 * scale + aa, 0.05 * scale, dSub) * 0.72;
		float subRim = exp(-dSub / (1.5 * scale)) * 0.30;
		rgb += hot * subLine + col * subRim;
		energy += subLine * 0.78 + subRim * 0.4;

		// Sharp angular multi-segment branching forks
		float numSegs = max(ceil(dist / segLen), 2.0);
		for(int f = 0; f < 6; ++f)
		{
			if(f >= forks)
				break;
			float fs = stepSeed + float(f + 1) * 31.3;
			float rootIdx = clamp(floor(mix(0.15, 0.85, hash11(fs)) * numSegs), 1.0, numSegs - 1.0);
			vec2 root = vec2(min(rootIdx * segLen, dist), boltVertexY(rootIdx, numSegs, stepSeed, amp));
			float side = (hash11(fs + 1.0) < 0.5) ? -1.0 : 1.0;
			float fAng = side * mix(0.48, 0.95, hash11(fs + 2.0));
			vec2 fDir = vec2(cos(fAng), sin(fAng));
			vec2 fPerp = vec2(-fDir.y, fDir.x);
			float fLen = mix(20.0, 48.0, hash11(fs + 3.0)) * scale;

			vec2 prev = root;
			float minFD = 1e5;
			for(int k = 1; k <= 3; ++k)
			{
				float fk = float(k) / 3.0;
				float fOff = (k == 3) ? 0.0 : (hash11(fs + float(k) * 19.1) * 2.0 - 1.0) * 5.0 * scale * jitter;
				vec2 cur = root + fDir * (fLen * fk) + fPerp * fOff;
				minFD = min(minFD, sdSegment(p, prev, cur));
				prev = cur;
			}
			float fLine = smoothstep(0.75 * scale + aa, 0.08 * scale, minFD);
			float fGlow = exp(-minFD / (1.8 * scale)) * 0.42;
			rgb += hot * fLine * 0.9 + col * fGlow;
			energy += fLine * 0.82 + fGlow * 0.5;
		}
	}

	// Crisp arc spark node at hook tip (0,0)
	float rHead = length(p);
	float hCore = exp(-(rHead * rHead) / max((2.6 * scale) * (2.6 * scale), 0.7)) * 0.92;
	rgb += hot * hCore;
	energy += hCore;

	float outA = clamp(energy * edgeY * vertColor.a, 0.0, 1.0);
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
