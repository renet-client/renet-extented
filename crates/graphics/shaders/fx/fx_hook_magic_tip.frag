#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (time_s, charge, appear, empower_pulse)
// gParams[1]: (angle_rad, spin_dir, inten, runes_enabled)
// gParams[2]: (accent.rgb, quad_ratio)
// gParams[3]: (core.rgb, seed_or_mode) // negative => single released rune glyph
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

mat2 rot2(float a)
{
	float s = sin(a);
	float c = cos(a);
	return mat2(c, -s, s, c);
}

float sdSegment(vec2 p, vec2 a, vec2 b)
{
	vec2 pa = p - a;
	vec2 ba = b - a;
	float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
	return length(pa - ba * h);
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

// Sharp crystalline diamond / needle spear along Y axis
float sdSpear(vec2 p, float halfLen, float halfW)
{
	vec2 ap = abs(p);
	float k = ap.x / max(halfW, 1e-4) + ap.y / max(halfLen, 1e-4) - 1.0;
	return k * min(halfW, halfLen) * 0.707;
}

float runeSdf(vec2 p, float glyphId)
{
	float id = floor(glyphId);
	float d = sdSegment(p, vec2(0.0, -0.46), vec2(0.0, 0.46));
	for(int k = 0; k < 3; ++k)
	{
		float hk = hash21(id * 7.13 + float(k) * 19.7);
		if(k == 2 && hk < 0.42)
			continue;
		int slot = int(floor(hk * 7.0));
		vec2 a = vec2(0.0, -0.35);
		vec2 b = vec2(0.32, -0.10);
		if(slot == 1) { a = vec2(0.0, -0.35); b = vec2(-0.32, -0.10); }
		else if(slot == 2) { a = vec2(-0.30, 0.04); b = vec2(0.30, 0.04); }
		else if(slot == 3) { a = vec2(0.0, 0.14); b = vec2(0.32, 0.44); }
		else if(slot == 4) { a = vec2(0.0, 0.14); b = vec2(-0.32, 0.44); }
		else if(slot == 5) { a = vec2(-0.28, -0.36); b = vec2(0.28, 0.36); }
		else if(slot == 6) { a = vec2(0.0, -0.05); b = vec2(0.32, -0.35); }
		d = min(d, sdSegment(p, a, b));
	}
	return d;
}

// Organic mottled energy texture inside thick filigree strokes
float manaMarble(vec2 p, float time)
{
	float m = sin(p.x * 9.5 + sin(p.y * 7.2 - time * 1.1))
	        * cos(p.y * 8.7 + cos(p.x * 6.4 + time * 0.9));
	return clamp(0.80 + 0.24 * m, 0.56, 1.12);
}

void addStroke(inout vec3 accumColor, inout float accumWeight, float d, float w, float aa, vec3 col, float weight)
{
	float line = smoothstep(w + aa, max(w - aa, 0.0), d);
	float halo = exp(-max(d - w * 0.4, 0.0) / max(w * 2.1, 0.015)) * 0.42;
	float m = (line + halo) * weight;
	accumColor += col * m;
	accumWeight += (line * 0.92 + halo * 0.36) * weight;
}

void addFilled(inout vec3 accumColor, inout float accumWeight, float d, float aa, vec3 col, float weight)
{
	float fill = smoothstep(aa, -aa, d);
	float edgeGlow = exp(-max(d, 0.0) / 0.045) * 0.38;
	float m = (fill + edgeGlow) * weight;
	accumColor += col * m;
	accumWeight += (fill * 0.95 + edgeGlow * 0.35) * weight;
}

void main()
{
	float modeVal = gFx.gParams[3].w;
	vec3 mainCol = vertColor.rgb;
	vec3 accentCol = gFx.gParams[2].rgb;
	vec3 coreCol = gFx.gParams[3].rgb;
	float alpha = vertColor.a;

	if(modeVal < 0.0)
	{
		vec2 p = (texCoord - 0.5) * 2.0;
		float d = runeSdf(p, -modeVal - 1.0);
		float aa = max(fwidth(d), 0.02);
		float stroke = smoothstep(0.075 + aa, 0.02, d);
		float halo = exp(-d * 4.5) * smoothstep(1.0, 0.25, length(p));
		float energy = stroke + halo * 0.72;
		vec3 col = (energy > 1e-4) ? clamp((coreCol * stroke + accentCol * halo * 0.72) / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(col, clamp(energy * alpha, 0.0, 1.0));
		return;
	}

	float time = gFx.gParams[0].x;
	float charge = clamp(gFx.gParams[0].y, 0.0, 1.0);
	float appear = clamp(gFx.gParams[0].z, 0.0, 1.0);
	float empower = clamp(gFx.gParams[0].w, 0.0, 1.5);
	float ang = gFx.gParams[1].x;
	float spin = gFx.gParams[1].y;
	float inten = max(gFx.gParams[1].z, 0.3);
	bool runesOn = gFx.gParams[1].w > 0.5;
	float quadRatio = max(gFx.gParams[2].w, 1.5);
	float glyphOffset = modeVal;

	vec2 pRaw = (texCoord - 0.5) * 2.0 * quadRatio;
	vec2 p = rot2(-ang * 0.30 * spin) * pRaw;
	float r = length(p);
	float th = atan(p.y, p.x);
	float aa = max(fwidth(r), 0.010);
	float fadeBorder = smoothstep(quadRatio, quadRatio * 0.68, r);
	float marble = manaMarble(p, time);

	float reveal1 = clamp(appear / 0.45, 0.0, 1.0);
	float reveal2 = clamp((appear - 0.15) / 0.50, 0.0, 1.0);
	float reveal3 = clamp((appear - 0.30) / 0.55, 0.0, 1.0);

	vec3 sealCol = vec3(0.0);
	float sealW = 0.0;

	// Soft ambient mystical mist & subtle dark backing for bright maps
	float swirl = 0.5 + 0.5 * sin(th * 4.0 - r * 3.8 + time * 1.8 * spin);
	float nebula = exp(-r * 1.28) * (0.28 + 0.24 * swirl) * mix(0.65, 1.0, charge);
	sealCol += mainCol * (nebula * inten * 0.52);
	sealW += nebula * 0.42;

	// 1. Hairline astrolabe guide circles
	addStroke(sealCol, sealW, abs(r - 1.01), 0.011, aa, mainCol, 0.85 * reveal1 * inten);
	addStroke(sealCol, sealW, abs(r - 0.90), 0.014, aa, accentCol, 0.90 * reveal1 * inten);
	addStroke(sealCol, sealW, abs(r - 0.72), 0.010, aa, mainCol, 0.72 * reveal2 * inten);
	addStroke(sealCol, sealW, abs(r - 0.46), 0.012, aa, accentCol, 0.82 * reveal2 * inten);
	addStroke(sealCol, sealW, abs(r - 0.29), 0.010, aa, coreCol, 0.85 * reveal3 * inten);

	// 2. Bold 8-pointed spiked Gothic star perimeter + inscribed octagram web
	float sector8 = mod(th + TAU / 16.0, TAU / 8.0) - TAU / 16.0;
	float isDiag = 0.5 + 0.5 * cos(th * 4.0);
	float spikeTip = mix(1.09, 1.26, isDiag) * mix(0.95, 1.04, charge);
	float spikeRoot = 0.88;
	float spikeWave = mix(spikeTip, spikeRoot, abs(sector8) / (TAU / 16.0));
	float dSpikeRim = abs(r - spikeWave) * 0.62;
	float spikeFill = max(r - spikeWave, 0.86 - r);
	addFilled(sealCol, sealW, spikeFill, aa * 1.4, accentCol * marble, 0.34 * reveal1 * inten);
	addStroke(sealCol, sealW, dSpikeRim, 0.018, aa, coreCol, 0.96 * reveal1 * inten);

	// 3. Sweeping outer crescent scythe blades (4 bold ornamental arcs hugging rim)
	for(int i = 0; i < 4; ++i)
	{
		float aBlade = float(i) * PI * 0.5 + 0.24;
		float dAng = atan(sin(th - aBlade), cos(th - aBlade));
		float crescentArch = mix(1.16, 0.94, smoothstep(0.0, 0.72, abs(dAng)));
		float crescentW = 0.052 * (1.0 - smoothstep(0.05, 0.70, abs(dAng)));
		float dScythe = abs(r - crescentArch) - crescentW;
		if(abs(dAng) < 0.72)
			addFilled(sealCol, sealW, dScythe, aa, mix(accentCol, coreCol, 0.45) * marble, 0.78 * reveal1 * inten);
	}

	// 4. Four corner orbital satellite medallions with inscribed triangles
	for(int m = 0; m < 4; ++m)
	{
		float ma = float(m) * PI * 0.5 + PI * 0.25;
		vec2 mc = vec2(cos(ma), sin(ma)) * 0.92;
		vec2 mp = p - mc;
		float mr = length(mp);
		if(mr < 0.26)
		{
			addStroke(sealCol, sealW, abs(mr - 0.175), 0.015, aa, coreCol, 0.94 * reveal2 * inten);
			addStroke(sealCol, sealW, abs(mr - 0.140), 0.008, aa, accentCol, 0.76 * reveal2 * inten);
			float dSubTri = abs(sdEquilateralTri(rot2(ma + ang * 0.4 * spin) * mp, 0.132));
			addStroke(sealCol, sealW, dSubTri, 0.011, aa, coreCol, 0.90 * reveal2 * inten);
		}
	}

	// 5. Symmetrical Baroque filigree scrollwork tendrils (S-curves & curled hooks inside r=0.30..0.85)
	if(r > 0.24 && r < 0.90 && reveal2 > 0.02)
	{
		// 4-fold curved filigree blades curving symmetrically out from diagonal axes
		float qAng = mod(th + PI * 0.25, PI * 0.5) - PI * 0.25;
		float sCurve = sin((r - 0.34) * 9.5) * 0.19;
		float curlW = mix(0.014, 0.056, sin(clamp((r - 0.28) / 0.58, 0.0, 1.0) * PI));
		float dFil1 = abs(qAng - sCurve) * r - curlW;
		float dFil2 = abs(qAng + sCurve * 0.72) * r - curlW * 0.70;
		float band = max(0.28 - r, r - 0.85);
		float dTendril = max(min(dFil1, dFil2), band);
		addFilled(sealCol, sealW, dTendril, aa, mix(mainCol, accentCol, 0.55) * marble, 0.82 * reveal2 * inten);

		// Crisp inner needle spikes / runes along r = 0.76..0.86 track
		if(runesOn && r > 0.73 && r < 0.88)
		{
			float rSec = TAU / 12.0;
			float rIdx = floor(mod(th, TAU) / rSec);
			float cAng = (rIdx + 0.5) * rSec;
			vec2 cp = rot2(-(cAng + PI * 0.5)) * (p - vec2(cos(cAng), sin(cAng)) * 0.805);
			vec2 rUv = cp / 0.068;
			if(abs(rUv.x) < 1.0 && abs(rUv.y) < 1.0)
			{
				float lit = clamp(charge * 12.0 - rIdx, 0.0, 1.0);
				float rd = runeSdf(rUv, glyphOffset + rIdx) * 0.068;
				addStroke(sealCol, sealW, rd, 0.012, aa, mix(accentCol, coreCol, lit), mix(0.55, 0.95, lit) * reveal3 * inten);
			}
		}
		// Inner serrated teeth ring around r = 0.62
		float tTooth = abs(mod(th, TAU / 24.0) / (TAU / 24.0) - 0.5) * 2.0;
		float dTeeth = max(abs(r - mix(0.66, 0.59, tTooth)), max(0.58 - r, r - 0.67));
		addStroke(sealCol, sealW, dTeeth, 0.009, aa, accentCol, 0.78 * reveal3 * inten);
	}

	// 6. Diagonal crystalline compass spear piercing NW <-> SE + perpendicular short guard spear
	vec2 pCross = rot2(PI * 0.25) * p;
	float dMainSpear = sdSpear(pCross, 1.04, 0.095);
	float dCrossSpear = sdSpear(vec2(pCross.y, -pCross.x), 0.76, 0.055);
	addFilled(sealCol, sealW, dMainSpear, aa, mix(accentCol, coreCol, 0.65) * marble, 0.92 * reveal2 * inten);
	addFilled(sealCol, sealW, dCrossSpear, aa, mainCol * marble, 0.68 * reveal2 * inten);
	// Bright beveled center ridge inside main spear
	addStroke(sealCol, sealW, abs(pCross.x) + step(1.0, abs(pCross.y)) * 10.0, 0.011, aa, coreCol, 0.95 * reveal3 * inten);

	// 7. Center ornate 8-petal star rose + glowing heart (replaces character in reference!)
	if(r < 0.36 && reveal3 > 0.02)
	{
		float starPetal = 0.14 + 0.14 * pow(abs(cos(th * 4.0 + ang * 0.7 * spin)), 2.2);
		float dStarRose = r - starPetal;
		addFilled(sealCol, sealW, dStarRose, aa, mix(accentCol, coreCol, 0.75) * marble, 0.95 * reveal3 * inten);
		float coreGlow = exp(-r * r * 52.0) * (0.9 + 0.15 * sin(time * 7.0));
		sealCol += coreCol * (coreGlow * inten);
		sealW += coreGlow * 0.85;
	}

	// 8. Orbiting mana wisps when charging/charged + stylized empower star wave
	int orbCount = (charge > 0.98) ? 4 : 2;
	float orbVis = (charge > 0.98) ? 0.95 : mix(0.25, 0.55, charge);
	for(int o = 0; o < 4; ++o)
	{
		if(o >= orbCount)
			break;
		float oAng = ang * 1.15 * spin + float(o) * TAU / float(orbCount);
		vec2 oPos = vec2(cos(oAng), sin(oAng)) * 1.32;
		float od = length(p - oPos);
		float oh = exp(-od * 12.0) * orbVis * inten;
		float oc = exp(-od * 38.0) * orbVis;
		sealCol += accentCol * (oh * 0.8) + coreCol * oc;
		sealW += oh * 0.5 + oc * 0.8;
	}
	if(empower > 0.01)
	{
		float eProg = 1.0 - clamp(empower, 0.0, 1.0);
		float empR = mix(0.85, 1.95, eProg) * (1.0 + 0.14 * cos(th * 4.0));
		addStroke(sealCol, sealW, abs(r - empR), 0.025, aa, coreCol, clamp(empower, 0.0, 1.0) * 0.9);
	}

	float contrastDisc = smoothstep(1.22, 0.76, r) * 0.38 * alpha * appear;
	float totalW = max(contrastDisc, sealW * alpha);
	float outAlpha = clamp(totalW * fadeBorder, 0.0, 1.0);
	vec3 darkBack = mainCol * vec3(0.09, 0.06, 0.16);
	vec3 outRgb = (totalW > 1e-4) ? clamp((darkBack * contrastDisc + sealCol * alpha) / totalW, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outAlpha);
}
