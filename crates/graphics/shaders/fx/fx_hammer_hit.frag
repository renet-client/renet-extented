#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (t 0..1, style 0..5, angle_rad, quad_ratio)
// gParams[1]: (seed_hash, glow_mul, 0, 0)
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

mat2 rot2(float a)
{
	float s = sin(a);
	float c = cos(a);
	return mat2(c, -s, s, c);
}

float sdEquilateralTri(vec2 p, float r)
{
	const float k = sqrt(3.0);
	p.x = abs(p.x) - r;
	p.y = p.y + r / k;
	if(p.x + k * p.y > 0.0)
		p = vec2(p.x - k * p.y, -k * p.x - p.y) * 0.5;
	p.x -= clamp(p.x, -2.0 * r, 0.0);
	return -length(p) * sign(p.y);
}

float sdBoxStroke(vec2 p, float r)
{
	vec2 d = abs(p) - vec2(r);
	return abs(length(max(d, 0.0)) + min(max(d.x, d.y), 0.0));
}

void addStroke(inout vec3 accumCol, inout float accumW, float d, float w, float aa, vec3 col, float weight, float glowMul)
{
	float line = smoothstep(w + aa, max(w - aa, 0.0), d);
	float glow = exp(-max(d - w * 0.4, 0.0) / max(w * 2.8, 0.02)) * 0.55 * glowMul;
	accumCol += col * ((line + glow) * weight);
	accumW += (line * 0.92 + glow * 0.42) * weight;
}

void main()
{
	float t = clamp(gFx.gParams[0].x, 0.0, 1.0);
	int style = int(round(gFx.gParams[0].y));
	float angle = gFx.gParams[0].z;
	float quadRatio = max(gFx.gParams[0].w, 1.5);
	float seed = gFx.gParams[1].x;
	float glowMul = clamp(gFx.gParams[1].y > 0.01 ? gFx.gParams[1].y : 1.0, 0.25, 2.5);

	vec3 baseCol = vertColor.rgb;
	vec3 brightCol = mix(baseCol, vec3(1.0), clamp(0.18 + 0.08 * glowMul, 0.14, 0.36));
	vec3 whiteCol = mix(baseCol, vec3(1.0), clamp(0.36 + 0.12 * glowMul, 0.30, 0.58));

	vec2 p = (texCoord - 0.5) * 2.0 * quadRatio;
	float r = length(p);
	float th = atan(p.y, p.x);
	float aa = max(fwidth(r), 0.012);
	float fadeBorder = smoothstep(quadRatio, quadRatio * 0.65, r);
	float ease = 1.0 - pow(1.0 - t, 3.0);

	vec3 rgb = vec3(0.0);
	float energy = 0.0;
	float outAlphaScale = vertColor.a;

	if(style == 1)
	{
		// Magic Circle (enhanced luminance, rich aura + signature double hexagram + octagram + diamond sigils)
		float reveal = min(t / 0.22, 1.0);
		float easeScale = 0.25 + 0.75 * (1.0 - pow(1.0 - reveal, 3.0));
		float driftOut = 1.0 + t * 0.18;
		float fade = (t < 0.7) ? 1.0 : (1.0 - pow((t - 0.7) / 0.3, 2.0));
		float rOut = 0.98 * easeScale * driftOut;
		float rMid = rOut * 0.86;
		float rIn = rOut * 0.54;
		float rotCw = seed * TAU + t * 1.35;
		float rotCcw = -rotCw * 1.45;
		float lw = 0.024;

		// Soft volumetric arcane glow fill & pulsing center bloom
		float aura = exp(-r * 1.55) * 0.58 * fade * glowMul;
		float ringGlow = exp(-abs(r - rOut) * 5.2) * 0.45 * fade * glowMul;
		rgb += baseCol * aura + brightCol * ringGlow;
		energy += (aura + ringGlow) * 0.72;

		// Outer double rim + 12 radial ticks
		addStroke(rgb, energy, abs(r - rOut), lw * 1.3, aa, baseCol, 0.95 * fade, glowMul);
		addStroke(rgb, energy, abs(r - rMid), lw * 0.85, aa, brightCol, 0.82 * fade, glowMul);
		float tickBand = smoothstep(rMid - 0.01, rMid + 0.01, r) * smoothstep(rOut + 0.01, rOut - 0.01, r);
		float tickD = abs(sin((th - rotCw) * 6.0)) * r * 0.16;
		addStroke(rgb, energy, tickD, lw * 0.8, aa, brightCol, tickBand * 0.88 * fade, glowMul);

		// Interlocking hexagram stars
		float dTri1 = abs(sdEquilateralTri(rot2(-rotCw) * p, rMid * 0.96));
		float dTri2 = abs(sdEquilateralTri(rot2(-rotCw + PI) * p, rMid * 0.96));
		addStroke(rgb, energy, min(dTri1, dTri2), lw * 0.95, aa, brightCol, 0.92 * fade, glowMul);

		// 6 glowing diamonds along outer track
		for(int i = 0; i < 6; ++i)
		{
			float da = rotCw + float(i) * TAU / 6.0;
			vec2 dp = rot2(-(da + PI * 0.25)) * (p - vec2(cos(da), sin(da)) * rOut * 0.93);
			float dd = max(abs(dp.x), abs(dp.y)) - 0.048 * easeScale;
			float fill = smoothstep(aa, -aa, dd) + exp(-max(dd, 0.0) * 18.0) * 0.55 * glowMul;
			rgb += brightCol * (fill * fade);
			energy += fill * 0.75 * fade;
		}

		// Counter-rotating inner circle + dual octagram squares
		addStroke(rgb, energy, abs(r - rIn), lw * 1.0, aa, brightCol, 0.92 * fade, glowMul);
		float dSq1 = sdBoxStroke(rot2(-rotCcw) * p, rIn * 0.68);
		float dSq2 = sdBoxStroke(rot2(-rotCcw + PI * 0.25) * p, rIn * 0.68);
		addStroke(rgb, energy, min(dSq1, dSq2), lw * 0.85, aa, whiteCol, 0.86 * fade, glowMul);

		// Core 4-point star & radiant heart flash
		vec2 pc = rot2(-rotCcw) * p;
		float dStar = abs(pc.x * pc.y);
		float starMask = exp(-r * 3.8) * smoothstep(0.06, 0.005, dStar) * (0.75 + 0.25 * sin(t * TAU * 3.0)) * glowMul;
		float centerFlash = exp(-r * r * 32.0) * fade * glowMul;
		rgb += whiteCol * (starMask * fade + centerFlash);
		energy += (starMask + centerFlash) * fade;
	}
	else if(style == 3)
	{
		// Blackhole: imploding accretion disk -> supernova explosion
		float split = 0.30;
		if(t < split)
		{
			float pIn = t / split;
			float rRing = 0.95 - 0.75 * pIn * pIn;
			float rVoid = 0.08 + 0.16 * pIn;
			float vis = 0.4 + 0.6 * pIn;
			float swirl = 0.6 + 0.4 * sin(th * 3.0 - r * 8.0 + pIn * 9.0);
			float acc = exp(-abs(r - rRing) * 8.5) * swirl * vis * glowMul;
			addStroke(rgb, energy, abs(r - rVoid), 0.028, aa, whiteCol, vis, glowMul);
			rgb += brightCol * acc;
			energy += acc * 0.85;
		}
		else
		{
			float pOut = (t - split) / (1.0 - split);
			float eo = 1.0 - pow(1.0 - pOut, 3.0);
			float fo = pow(1.0 - pOut, 1.5);
			float rOut = 0.16 + 1.12 * eo;
			addStroke(rgb, energy, abs(r - rOut), 0.045 * (1.0 - 0.5 * pOut), aa, brightCol, fo, glowMul);
			addStroke(rgb, energy, abs(r - rOut * 0.66), 0.024, aa, whiteCol, 0.82 * fo, glowMul);
			if(pOut < 0.35)
			{
				float cf = 1.0 - pOut / 0.35;
				float flash = exp(-r * r * 14.0) * cf * glowMul;
				rgb += whiteCol * flash;
				energy += flash;
			}
		}
	}
	else if(style == 4)
	{
		// Directional Crescent Slash aligned along angle
		float fade = pow(1.0 - t, 1.4);
		vec2 ps = rot2(-angle) * p + vec2(0.36, 0.0);
		float sr = length(ps);
		float sth = atan(ps.y, ps.x);
		float mainR = 0.38 + 0.72 * ease;
		float arcSpan = smoothstep(1.12, 0.15, abs(sth));
		float crescentW = 0.14 * fade * cos(clamp(sth / 1.12, -1.0, 1.0) * PI * 0.5);
		float dMain = abs(sr - mainR);
		float slashLine = smoothstep(crescentW + aa, 0.005, dMain) * arcSpan;
		float slashGlow = exp(-dMain / max(0.08 * fade, 0.02)) * 0.65 * arcSpan * glowMul;
		rgb += whiteCol * slashLine + baseCol * slashGlow;
		energy += (slashLine + slashGlow) * fade;

		float leadR = mainR + 0.12 * ease;
		addStroke(rgb, energy, abs(sr - leadR) + (1.0 - arcSpan) * 2.0, 0.025 * fade, aa, whiteCol, 0.85 * fade, glowMul);
	}
	else
	{
		// Shockwave Nova (0), Particle flash (2), New Year frost nova (5)
		float fade = pow(1.0 - t, 1.55);
		float rOut = 0.14 + 1.05 * ease;
		addStroke(rgb, energy, abs(r - rOut), 0.055 * (1.0 - 0.55 * t), aa, baseCol, 0.92 * fade, glowMul);
		float tFast = min(t * 1.35, 1.0);
		if(tFast < 1.0)
		{
			float rIn = 0.08 + 0.95 * (1.0 - pow(1.0 - tFast, 2.0));
			float fIn = pow(1.0 - tFast, 2.0);
			addStroke(rgb, energy, abs(r - rIn), 0.028, aa, whiteCol, 0.95 * fIn, glowMul);
		}
		if(t < 0.45)
		{
			float cf = 1.0 - t / 0.45;
			float core = exp(-r * r * mix(8.0, 24.0, t)) * cf * glowMul;
			float rays = exp(-r * 2.2) * pow(abs(cos((th - seed * TAU - t * 1.4) * 4.0)), 6.0) * cf * glowMul;
			rgb += whiteCol * (core + rays * 0.85);
			energy += (core + rays) * cf;
		}
	}

	float outA = clamp(energy * fadeBorder * outAlphaScale, 0.0, 1.0);
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
