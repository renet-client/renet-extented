#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (t 0..1, style 0..5, rot_offset, quad_ratio)
// gParams[1]: (seed_hash, is_rgb, hue_base, 0)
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

vec3 spectrum(float h)
{
	return 0.52 + 0.48 * cos(TAU * (fract(h) + vec3(0.0, 0.333, 0.667)));
}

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

float sdSegment(vec2 p, vec2 a, vec2 b)
{
	vec2 pa = p - a;
	vec2 ba = b - a;
	float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
	return length(pa - ba * h);
}

void addStroke(inout vec3 accumCol, inout float accumW, float d, float w, float aa, vec3 col, float weight)
{
	float line = smoothstep(w + aa, max(w - aa, 0.0), d);
	float glow = exp(-max(d - w * 0.35, 0.0) / max(w * 2.6, 0.018)) * 0.52;
	accumCol += col * ((line + glow) * weight);
	accumW += (line * 0.92 + glow * 0.40) * weight;
}

void main()
{
	float t = clamp(gFx.gParams[0].x, 0.0, 1.0);
	int style = int(round(gFx.gParams[0].y));
	float rotOffset = gFx.gParams[0].z;
	float quadRatio = max(gFx.gParams[0].w, 1.35);
	float seed = gFx.gParams[1].x;
	bool isRgb = gFx.gParams[1].y > 0.5;
	float hueBase = gFx.gParams[1].z;

	vec2 p = (texCoord - 0.5) * 2.0 * quadRatio;
	float r = length(p);
	float th = atan(p.y, p.x);
	float aa = max(fwidth(r), 0.014);
	float fadeBorder = smoothstep(quadRatio, quadRatio * 0.68, r);
	float ease = 1.0 - pow(1.0 - t, 3.0);

	vec3 baseCol = isRgb
		? spectrum(hueBase + (th / TAU) * 0.55 - t * 0.85 + r * 0.18)
		: vertColor.rgb;
	vec3 brightCol = mix(baseCol, vec3(1.0), isRgb ? 0.22 : 0.34);
	vec3 whiteCol = mix(baseCol, vec3(1.0), isRgb ? 0.44 : 0.62);

	vec3 rgb = vec3(0.0);
	float energy = 0.0;

	if(style == 0)
	{
		// Sonar Ping: crisp UI/aim double radar ring + center tap dot
		float fade = pow(1.0 - t, 1.55);
		float rOut = 0.16 + 0.88 * ease;
		float wOut = 0.036 * (1.0 - 0.45 * t);
		addStroke(rgb, energy, abs(r - rOut), wOut, aa, brightCol, 0.95 * fade);

		float t2 = clamp((t - 0.08) / 0.68, 0.0, 1.0);
		if(t > 0.08 && t2 < 1.0)
		{
			float f2 = pow(1.0 - t2, 1.85);
			float rIn = 0.10 + 0.64 * (1.0 - pow(1.0 - t2, 2.4));
			addStroke(rgb, energy, abs(r - rIn), 0.020, aa, whiteCol, 0.85 * f2);
		}
		if(t < 0.35)
		{
			float cf = 1.0 - t / 0.35;
			float dotFlash = exp(-r * r * mix(22.0, 64.0, t)) * cf * cf;
			rgb += whiteCol * dotFlash * 1.1;
			energy += dotFlash * 1.0;
		}
	}
	else if(style == 1)
	{
		// Target Lock: 4 tactical brackets snapping inward onto the cursor + tick cross
		float snap = 1.0 - pow(1.0 - min(t / 0.42, 1.0), 3.0);
		float holdFade = (t < 0.65) ? 1.0 : (1.0 - pow((t - 0.65) / 0.35, 1.7));
		float boxR = mix(0.92, 0.42, snap) + t * 0.08;
		float cornerLen = boxR * 0.36;
		float spin = rotOffset + (1.0 - snap) * 0.28 + t * 0.20;
		vec2 q = rot2(-spin) * p;
		vec2 qa = abs(q);
		float bw = 0.026;

		float dH = sdSegment(qa, vec2(boxR - cornerLen, boxR), vec2(boxR, boxR));
		float dV = sdSegment(qa, vec2(boxR, boxR - cornerLen), vec2(boxR, boxR));
		addStroke(rgb, energy, min(dH, dV), bw, aa, whiteCol, 0.96 * holdFade);

		// Subtle outer scanner circle + axial ticks
		float scanR = 0.22 + 0.72 * ease;
		addStroke(rgb, energy, abs(r - scanR), 0.016, aa, baseCol, 0.55 * pow(1.0 - t, 1.4));

		float tickGap = boxR * 0.34;
		float tickOuter = boxR * 0.62;
		float ax = min(
			sdSegment(qa, vec2(tickGap, 0.0), vec2(tickOuter, 0.0)),
			sdSegment(qa, vec2(0.0, tickGap), vec2(0.0, tickOuter))
		);
		addStroke(rgb, energy, ax, 0.018, aa, brightCol, 0.80 * holdFade);

		if(t < 0.28)
		{
			float cf = 1.0 - t / 0.28;
			float pin = exp(-r * r * 52.0) * cf;
			rgb += whiteCol * pin;
			energy += pin;
		}
	}
	else if(style == 2)
	{
		// Glint Burst: sleek directional light needles & optical micro-flares
		float fade = pow(1.0 - t, 1.35);
		float rush = 1.0 - pow(1.0 - t, 2.5);
		const int RAYS = 10;
		for(int i = 0; i < RAYS; ++i)
		{
			float fi = float(i);
			float h0 = fract(sin(seed * 91.7 + fi * 12.9898) * 43758.5453);
			float h1 = fract(sin(seed * 37.3 + fi * 78.233) * 19341.1234);
			float ang = (fi / float(RAYS)) * TAU + (h0 - 0.5) * 0.32 + rotOffset;
			vec2 dir = vec2(cos(ang), sin(ang));
			float dStart = 0.08 + (0.45 + 0.38 * h1) * rush * 0.72;
			float needleLen = (0.18 + 0.14 * h0) * (1.0 - t * 0.55);
			float dRay = sdSegment(p, dir * dStart, dir * (dStart + needleLen));
			float glint = 0.65 + 0.35 * sin(t * TAU * 3.0 + h1 * 12.0);
			addStroke(rgb, energy, dRay, 0.015 * fade, aa, whiteCol, 0.90 * fade * glint);
		}
		if(t < 0.40)
		{
			float cf = 1.0 - t / 0.40;
			vec2 ps = rot2(-rotOffset) * p;
			float cross = exp(-abs(ps.x) * 18.0) * exp(-abs(ps.y) * 3.8)
			            + exp(-abs(ps.y) * 18.0) * exp(-abs(ps.x) * 3.8);
			float core = exp(-r * r * 28.0);
			float mask = (cross * 0.72 + core) * cf;
			rgb += whiteCol * mask;
			energy += mask;
		}
	}
	else if(style == 3)
	{
		// Magic Circle: high-precision arcane seal tuned cleanly for cursors
		float reveal = min(t / 0.22, 1.0);
		float easeScale = 0.26 + 0.74 * (1.0 - pow(1.0 - reveal, 3.0));
		float driftOut = 1.0 + t * 0.14;
		float fade = (t < 0.68) ? 1.0 : (1.0 - pow((t - 0.68) / 0.32, 2.0));
		float rOut = 0.92 * easeScale * driftOut;
		float rMid = rOut * 0.85;
		float rIn = rOut * 0.52;
		float rotCw = seed * TAU + t * 1.45;
		float rotCcw = -rotCw * 1.45;
		float lw = 0.024;

		float aura = exp(-r * 1.65) * 0.52 * fade;
		float ringGlow = exp(-abs(r - rOut) * 5.6) * 0.42 * fade;
		rgb += baseCol * aura + brightCol * ringGlow;
		energy += (aura + ringGlow) * 0.70;

		addStroke(rgb, energy, abs(r - rOut), lw * 1.25, aa, brightCol, 0.92 * fade);
		addStroke(rgb, energy, abs(r - rMid), lw * 0.85, aa, whiteCol, 0.78 * fade);
		float tickBand = smoothstep(rMid - 0.01, rMid + 0.01, r) * smoothstep(rOut + 0.01, rOut - 0.01, r);
		float tickD = abs(sin((th - rotCw) * 6.0)) * r * 0.16;
		addStroke(rgb, energy, tickD, lw * 0.80, aa, whiteCol, tickBand * 0.85 * fade);

		float dTri1 = abs(sdEquilateralTri(rot2(-rotCw) * p, rMid * 0.96));
		float dTri2 = abs(sdEquilateralTri(rot2(-rotCw + PI) * p, rMid * 0.96));
		addStroke(rgb, energy, min(dTri1, dTri2), lw * 0.95, aa, brightCol, 0.90 * fade);

		for(int i = 0; i < 6; ++i)
		{
			float da = rotCw + float(i) * TAU / 6.0;
			vec2 dp = rot2(-(da + PI * 0.25)) * (p - vec2(cos(da), sin(da)) * rOut * 0.92);
			float dd = max(abs(dp.x), abs(dp.y)) - 0.044 * easeScale;
			float fill = smoothstep(aa, -aa, dd) + exp(-max(dd, 0.0) * 18.0) * 0.50;
			rgb += whiteCol * (fill * fade);
			energy += fill * 0.72 * fade;
		}

		addStroke(rgb, energy, abs(r - rIn), lw * 0.95, aa, whiteCol, 0.92 * fade);
		float dSq1 = sdBoxStroke(rot2(-rotCcw) * p, rIn * 0.68);
		float dSq2 = sdBoxStroke(rot2(-rotCcw + PI * 0.25) * p, rIn * 0.68);
		addStroke(rgb, energy, min(dSq1, dSq2), lw * 0.85, aa, whiteCol, 0.85 * fade);

		float centerFlash = exp(-r * r * 36.0) * fade;
		rgb += whiteCol * centerFlash;
		energy += centerFlash;
	}
	else if(style == 4)
	{
		// Aperture Snap: rotating prism/iris frames + sharp diamond pulse
		float fade = pow(1.0 - t, 1.45);
		float spinA = rotOffset + t * 1.85;
		float spinB = rotOffset - t * 1.25 + PI * 0.25;
		float rA = 0.22 + 0.58 * ease;
		float rB = 0.14 + 0.44 * ease;

		float dBoxA = sdBoxStroke(rot2(-spinA) * p, rA);
		float dBoxB = sdBoxStroke(rot2(-spinB) * p, rB);
		addStroke(rgb, energy, dBoxA, 0.026 * (1.0 - 0.35 * t), aa, brightCol, 0.92 * fade);
		addStroke(rgb, energy, dBoxB, 0.020, aa, whiteCol, 0.88 * fade);

		// 4 prism ticks on outer rim
		vec2 qr = rot2(-spinA) * p;
		vec2 qra = abs(qr);
		float tick = sdSegment(qra, vec2(rA * 1.05, rA * 1.05), vec2(rA * 1.28, rA * 1.28));
		addStroke(rgb, energy, tick, 0.018, aa, whiteCol, 0.78 * fade);

		if(t < 0.38)
		{
			float cf = 1.0 - t / 0.38;
			float flash = exp(-r * r * 32.0) * cf;
			rgb += whiteCol * flash;
			energy += flash;
		}
	}
	else
	{
		// Chromatic Wave (style == 5): subtle RGB spectral dispersion ring + micro-sparks
		float fade = pow(1.0 - t, 1.45);
		float rBase = 0.15 + 0.86 * ease;
		float split = 0.055 * (1.0 - 0.3 * t);
		float w = 0.026 * (1.0 - 0.4 * t);

		vec3 cR = mix(baseCol, vec3(1.0, 0.28, 0.38), 0.55);
		vec3 cG = mix(baseCol, vec3(0.32, 1.0, 0.65), 0.55);
		vec3 cB = mix(baseCol, vec3(0.35, 0.65, 1.0), 0.55);
		addStroke(rgb, energy, abs(r - (rBase + split)), w, aa, cR, 0.88 * fade);
		addStroke(rgb, energy, abs(r - rBase), w * 1.1, aa, mix(cG, whiteCol, 0.35), 0.92 * fade);
		addStroke(rgb, energy, abs(r - max(rBase - split, 0.02)), w, aa, cB, 0.88 * fade);

		for(int i = 0; i < 6; ++i)
		{
			float fi = float(i);
			float a = seed * TAU + fi * (TAU / 6.0) + t * 1.4;
			vec2 sp = vec2(cos(a), sin(a)) * (rBase + 0.08 * sin(fi * 3.1));
			float sd = length(p - sp);
			float spark = exp(-sd * sd * 320.0) * fade;
			rgb += whiteCol * spark * 0.95;
			energy += spark * 0.85;
		}
	}

	float outA = clamp(energy * fadeBorder * vertColor.a, 0.0, 1.0);
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
