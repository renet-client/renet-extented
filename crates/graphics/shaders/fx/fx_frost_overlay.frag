#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (frost_progress 0..1, thaw_flash 0..1, time_s, aspect)
// gParams[1]: (snowflakes_enabled 0/1, intensity, 0, 0)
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

float hash21(vec2 p)
{
	p = fract(p * vec2(123.34, 456.21));
	p += dot(p, p + 45.32);
	return fract(p.x * p.y);
}

vec2 hash22(vec2 p)
{
	vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
	p3 += dot(p3, p3.yzx + 33.33);
	return fract((p3.xx + p3.yz) * p3.zy);
}

float valueNoise(vec2 p)
{
	vec2 i = floor(p);
	vec2 f = fract(p);
	vec2 u = f * f * (3.0 - 2.0 * f);
	float a = hash21(i);
	float b = hash21(i + vec2(1.0, 0.0));
	float c = hash21(i + vec2(0.0, 1.0));
	float d = hash21(i + vec2(1.0, 1.0));
	return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float fbm(vec2 p)
{
	float sum = 0.0;
	float amp = 0.5;
	mat2 m = mat2(0.8, 0.6, -0.6, 0.8);
	for(int i = 0; i < 4; ++i)
	{
		sum += amp * valueNoise(p);
		p = m * p * 2.05 + vec2(13.1, 7.7);
		amp *= 0.5;
	}
	return sum;
}

float voronoiEdge(vec2 x)
{
	vec2 n = floor(x);
	vec2 f = fract(x);
	vec2 mg = vec2(0.0);
	vec2 mr = vec2(0.0);
	float md = 8.0;
	for(int j = -1; j <= 1; ++j)
	{
		for(int i = -1; i <= 1; ++i)
		{
			vec2 g = vec2(float(i), float(j));
			vec2 o = hash22(n + g);
			vec2 r = g + o - f;
			float d = dot(r, r);
			if(d < md)
			{
				md = d;
				mr = r;
				mg = g;
			}
		}
	}
	float edge = 8.0;
	for(int j = -1; j <= 1; ++j)
	{
		for(int i = -1; i <= 1; ++i)
		{
			vec2 g = mg + vec2(float(i), float(j));
			vec2 o = hash22(n + g);
			vec2 r = g + o - f;
			if(dot(mr - r, mr - r) > 1e-5)
				edge = min(edge, dot(0.5 * (mr + r), normalize(r - mr)));
		}
	}
	return edge;
}

float snowflakeSdf(vec2 p, float rotAng)
{
	float s = sin(rotAng);
	float c = cos(rotAng);
	p = mat2(c, -s, s, c) * p;
	float a = atan(p.y, p.x);
	float r = length(p);
	float sector = TAU / 6.0;
	float ma = mod(a + sector * 0.5, sector) - sector * 0.5;
	vec2 sp = vec2(cos(ma), abs(sin(ma))) * r;
	float dMain = max(sp.y - 0.06, sp.x - 0.88);
	dMain = max(dMain, -sp.x);
	vec2 b1 = sp - vec2(0.42, 0.0);
	float dBranch1 = max(abs(b1.x - b1.y * 0.72) - 0.045, b1.y - 0.28);
	dBranch1 = max(dBranch1, -b1.y);
	vec2 b2 = sp - vec2(0.66, 0.0);
	float dBranch2 = max(abs(b2.x - b2.y * 0.72) - 0.038, b2.y - 0.16);
	dBranch2 = max(dBranch2, -b2.y);
	return min(dMain, min(dBranch1, dBranch2));
}

void main()
{
	float progress = clamp(gFx.gParams[0].x, 0.0, 1.0);
	float thawFlash = clamp(gFx.gParams[0].y, 0.0, 1.0);
	float time = gFx.gParams[0].z;
	float aspect = max(gFx.gParams[0].w, 0.5);
	bool showFlakes = gFx.gParams[1].x > 0.5;
	float intensity = max(gFx.gParams[1].y, 0.1);

	if(progress <= 0.002 && thawFlash <= 0.002)
	{
		FragClr = vec4(0.0);
		return;
	}

	vec2 uv = texCoord;
	vec2 centered = uv - 0.5;
	vec2 pAspect = vec2(centered.x * aspect, centered.y);

	// Strict <= 15% border coverage from screen edges and corners
	float edgeDist = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
	float cornerDist = min(min(length(uv), length(uv - vec2(1.0, 0.0))), min(length(uv - vec2(0.0, 1.0)), length(uv - vec2(1.0, 1.0))));
	float cornerBoost = clamp(1.0 - cornerDist * 3.8, 0.0, 1.0);
	float maxReach = mix(0.015, 0.145, pow(progress, 0.85)) * mix(0.68, 1.0, cornerBoost);

	// Static organic frost noise (only on outer ice rim)
	float nFine = fbm(pAspect * 18.0);
	float nFern = fbm(pAspect * 34.0 - vec2(nFine * 1.4, nFine * 1.1));
	float vorEdge = voronoiEdge(pAspect * 28.0 + vec2(nFine * 0.7));

	float rimReach = maxReach * 0.46;
	float frostField = rimReach - edgeDist + (nFine - 0.50) * (0.045 * progress) + (nFern - 0.50) * 0.022;

	// Ice and static snowflakes live only on the outer rim; inner transition is smooth soft glow
	float iceRim = smoothstep(-0.008, 0.026, frostField) * (0.55 + 0.45 * nFern);
	float crystalRidge = (1.0 - smoothstep(0.02, 0.13, vorEdge)) * smoothstep(-0.005, 0.028, frostField) * (0.55 + 0.45 * progress);
	float glowBand = exp(-max(edgeDist - rimReach * 0.35, 0.0) / max(maxReach * 0.50, 0.012))
		* smoothstep(maxReach * 1.05, 0.0, edgeDist) * progress;

	// Static snowflakes embedded seamlessly as part of the outer ice texture
	float flakeMask = 0.0;
	if(showFlakes && progress > 0.05)
	{
		vec2 cellUv = pAspect * 9.5;
		vec2 cellId = floor(cellUv);
		vec2 local = fract(cellUv) - 0.5;
		float seed = hash21(cellId);
		if(seed > 0.46)
		{
			vec2 jitter = (hash22(cellId + 9.2) - 0.5) * 0.36;
			vec2 fp = (local - jitter) * mix(3.2, 2.2, fract(seed * 13.7));
			float dFlake = snowflakeSdf(fp, seed * TAU);
			float flakeShape = smoothstep(0.055, -0.02, dFlake);
			float rimPresence = smoothstep(-0.004, 0.024, frostField);
			flakeMask = flakeShape * rimPresence * (0.45 + 0.45 * seed) * progress;
		}
	}

	// Early unfreeze burst (crisp shatter wave clearing outward)
	float flashBoost = 0.0;
	if(thawFlash > 0.01)
	{
		float waveR = (1.0 - thawFlash) * 0.95;
		float ringD = abs(length(pAspect) - waveR);
		flashBoost = exp(-ringD * 22.0) * thawFlash * (0.65 + 0.70 * (1.0 - smoothstep(0.02, 0.16, vorEdge)));
	}

	vec3 iceTint = vertColor.rgb;
	vec3 glowBlue = iceTint * vec3(0.45, 0.80, 1.0);
	vec3 frostWhite = mix(iceTint, vec3(0.94, 0.99, 1.0), 0.78);

	float iceAlpha = (iceRim * 0.55 + crystalRidge * 0.48 + flakeMask * 0.72) * intensity;
	float glowAlpha = glowBand * 0.38 * intensity;
	float totalEnergy = iceAlpha + glowAlpha + flashBoost * 0.70;
	vec3 col = mix(glowBlue, iceTint, clamp(iceRim * 0.85 + 0.18, 0.0, 1.0));
	col = mix(col, frostWhite, clamp(crystalRidge * 0.70 + flakeMask * 0.85 + flashBoost * 0.90, 0.0, 1.0));

	float outA = clamp(totalEnergy * vertColor.a, 0.0, 0.82);
	FragClr = vec4(col, outA);
}
