#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (u_hook, u_tee, dist_px, half_width_px)
// gParams[1]: (time_s, spin, flow_dir, inten)
// gParams[2]: (accent.rgb, scale)
// gParams[3]: (core.rgb, runes_and_cid)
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

float hash21(float x)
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

mat2 rot2(float a)
{
	float s = sin(a);
	float c = cos(a);
	return mat2(c, -s, s, c);
}

float beamRuneSdf(vec2 p, float glyphId)
{
	float id = floor(glyphId);
	float d = sdSegment(p, vec2(0.0, -0.44), vec2(0.0, 0.44));
	for(int k = 0; k < 2; ++k)
	{
		float hk = hash21(id * 5.71 + float(k) * 13.3);
		int slot = int(floor(hk * 6.0));
		vec2 a = vec2(0.0, -0.28);
		vec2 b = vec2(0.30, -0.04);
		if(slot == 1) { a = vec2(0.0, -0.28); b = vec2(-0.30, -0.04); }
		else if(slot == 2) { a = vec2(-0.28, 0.0); b = vec2(0.28, 0.0); }
		else if(slot == 3) { a = vec2(0.0, 0.12); b = vec2(0.30, 0.40); }
		else if(slot == 4) { a = vec2(0.0, 0.12); b = vec2(-0.30, 0.40); }
		else if(slot == 5) { a = vec2(-0.24, -0.34); b = vec2(0.24, 0.34); }
		d = min(d, sdSegment(p, a, b));
	}
	return d;
}

void main()
{
	float uHook = gFx.gParams[0].x;
	float uTee = gFx.gParams[0].y;
	float dist = max(gFx.gParams[0].z, 1.0);
	float halfW = max(gFx.gParams[0].w, 1.0);
	float totalLen = dist / max(uTee - uHook, 1e-4);

	float time = gFx.gParams[1].x;
	float spin = gFx.gParams[1].y;
	float flow = gFx.gParams[1].z;
	float inten = max(gFx.gParams[1].w, 0.3);

	vec3 mainCol = vertColor.rgb;
	vec3 accentCol = gFx.gParams[2].rgb;
	float scale = max(gFx.gParams[2].w, 0.25);
	vec3 coreCol = gFx.gParams[3].rgb;
	bool runesOn = gFx.gParams[3].w >= 0.0;
	float cid = abs(gFx.gParams[3].w);

	// World pixel space relative to hook head (0,0) -> tee (dist,0)
	vec2 p = vec2((texCoord.x - uHook) * totalLen, (texCoord.y - 0.5) * 2.0 * halfW);
	float aa = max(length(fwidth(p)), 0.7);
	float envX = smoothstep(-1.5 * scale, 10.0 * scale, p.x) * smoothstep(dist + 1.5 * scale, dist - 20.0 * scale, p.x);
	float beamClip = smoothstep(-3.0 * scale, 2.0 * scale, p.x) * smoothstep(dist + 2.0 * scale, dist - 10.0 * scale, p.x);
	float edgeY = smoothstep(halfW, halfW * 0.55, abs(p.y));

	vec3 rgb = vec3(0.0);
	float energy = 0.0;
	vec3 highlightCol = mix(mainCol, coreCol, 0.38);
	vec3 runeCol = mix(accentCol, coreCol, 0.32);
	float beamBack = 0.0;

	if(beamClip > 0.001)
	{
		// Subtle contrast sheath behind the rope so color stays saturated over bright maps
		float dY = abs(p.y);
		float wEnv = max(envX, 0.28) * beamClip;
		beamBack = exp(-dY / (4.8 * scale)) * 0.36 * wEnv;

		// 1. Saturated arcane core filament + outer colored aura matching magic circle
		float manaWave = 0.80 + 0.20 * sin(p.x * (0.14 / scale) + time * 11.5 * spin);
		float aura = exp(-dY / (4.0 * scale)) * 0.44 * manaWave * inten * wEnv;
		float spineBody = smoothstep(2.0 * scale + aa, 0.30 * scale, dY) * 0.90 * wEnv;
		float spineCore = smoothstep(0.65 * scale + aa, 0.0, dY) * 0.38 * wEnv;
		vec3 spineCol = mix(mainCol, accentCol, 0.28);

		rgb += mainCol * aura + spineCol * spineBody + highlightCol * spineCore;
		energy += aura + spineBody + spineCore;

		// 2. Two delicate braided mana threads channeling inward toward the magic circle (+time -> -x)
		float braidEnv = smoothstep(0.0, 14.0 * scale, p.x) * smoothstep(dist, dist - 22.0 * scale, p.x);
		for(int t = 0; t < 2; ++t)
		{
			float ph = p.x * (TAU / (48.0 * scale)) + time * 9.0 * spin + float(t) * PI;
			float wy = sin(ph) * 3.4 * scale * braidEnv;
			float depth = 0.65 + 0.35 * cos(ph);
			float wLine = (0.60 + 0.30 * depth) * scale;
			float bd = abs(p.y - wy);
			float bCore = smoothstep(wLine + aa, max(wLine - aa, 0.0), bd);
			float bHalo = exp(-bd / (1.4 * scale)) * 0.40;
			vec3 tCol = (t == 0) ? accentCol : mainCol;
			float m = (bCore * 0.88 + bHalo) * depth * inten * beamClip;
			rgb += tCol * m;
			energy += m;
		}

		// 3. Mana surges / motes clearly streaming FROM tee (dist) INTO magic circle (0)
		for(int sIdx = 0; sIdx < 4; ++sIdx)
		{
			float laneSeed = hash21(float(sIdx) * 17.3 + cid * 7.1);
			float uStream = fract(time * (1.25 + 0.45 * laneSeed) * spin + float(sIdx) * 0.25);
			// uStream increases 0->1, so headX moves dist -> 0 (into the circle!)
			float headX = dist * (1.0 - uStream);
			// Elongated teardrop tail trailing toward tee (+x)
			float dx = p.x - headX;
			float laneY = sin(uStream * TAU + laneSeed * TAU) * mix(4.2, 0.5, uStream) * scale;
			float dy = p.y - laneY;
			if(dx > -3.5 * scale && dx < 28.0 * scale)
			{
				float tailFade = (dx < 0.0) ? smoothstep(-3.5 * scale, 0.0, dx) : exp(-dx / (9.5 * scale));
				float radialFade = exp(-abs(dy) / (1.45 * scale));
				float fadeEnds = sin(uStream * PI);
				float streamIntensity = tailFade * radialFade * fadeEnds * inten * beamClip;
				vec3 sCol = mix(mainCol, highlightCol, tailFade * 0.55);
				rgb += sCol * streamIntensity;
				energy += streamIntensity;
			}
		}

		// 4. Compact crisp flowing arcane glyphs drifting toward circle
		if(runesOn && braidEnv > 0.08 && abs(p.y) < 7.5 * scale)
		{
			float spacing = 26.0 * scale;
			float shifted = p.x + time * 72.0 * spin;
			float cellId = floor(shifted / spacing);
			vec2 cellP = vec2(mod(shifted, spacing) - spacing * 0.5, p.y) / (5.0 * scale);
			if(abs(cellP.x) < 0.72 && abs(cellP.y) < 0.72)
			{
				float rd = beamRuneSdf(cellP, abs(cellId * 7.0 + cid * 131.0)) * (5.0 * scale);
				float shimmer = 0.68 + 0.32 * sin(time * 9.0 + cellId * 2.1);
				float rLine = smoothstep(0.9 * scale + aa, 0.15 * scale, rd);
				float rm = rLine * shimmer * braidEnv * inten;
				rgb += runeCol * rm;
				energy += rm;
			}
		}
	}

	// 5. Refined ornate hook head star seal at (0, 0) (mana vortex sink)
	float headBack = 0.0;
	float rHead = length(p);
	if(rHead < 18.0 * scale)
	{
		headBack = exp(-rHead / (7.5 * scale)) * 0.38;
		float headR = 7.8 * scale;
		float headAng = time * ((flow > 0.0) ? 4.2 : 10.0) * spin;
		float ringD = abs(rHead - headR);
		float ringM = smoothstep(1.0 * scale + aa, 0.18 * scale, ringD) + exp(-ringD / (1.8 * scale)) * 0.42;
		float thH = atan(p.y, p.x) - headAng;
		float star4 = 0.62 + 0.48 * pow(abs(cos(thH * 2.0)), 3.0);
		float prongD = abs(rHead - headR * star4);
		float prongM = smoothstep(0.9 * scale + aa, 0.15 * scale, prongD) * 0.92;
		float headBloom = exp(-rHead / (7.5 * scale)) * 0.52 * inten;
		float headHeart = exp(-(rHead * rHead) / max((3.2 * scale) * (3.2 * scale), 0.8)) * 0.88;

		float wHead = ringM * 0.85 + headHeart * 0.9 + prongM + headBloom;
		rgb += highlightCol * (ringM * 0.85 + headHeart * 0.9) + accentCol * prongM + mainCol * headBloom;
		energy += wHead;
	}

	float rawBack = max(beamBack, headBack);
	float effBack = rawBack * (1.0 - clamp(energy * 0.72, 0.0, 0.88));
	float totalW = effBack + energy;
	vec3 darkBack = mainCol * vec3(0.10, 0.07, 0.16);
	float outA = clamp(max(rawBack, energy) * edgeY * vertColor.a, 0.0, 1.0);
	vec3 outRgb = (totalW > 1e-4) ? clamp((darkBack * effBack + rgb) / totalW, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
