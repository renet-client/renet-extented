#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Stylized per-style shock pulses replacing plain circles:
// gParams[0]: (progress 0..1, style_id 0=magic 1=wind 2=rainbow 3=lightning 4=tether, rotation, scale)
// gParams[1]: (core.rgb, seed)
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

void main()
{
	float prog = clamp(gFx.gParams[0].x, 0.0, 1.0);
	int style = int(round(gFx.gParams[0].y));
	float rot = gFx.gParams[0].z;
	float seed = gFx.gParams[1].w;

	vec2 p = rot2(-rot) * ((texCoord - 0.5) * 2.0);
	float r = length(p);
	float th = atan(p.y, p.x);
	float aa = max(fwidth(r), 0.018);
	float fade = smoothstep(1.0, 0.65, r);

	vec3 mainCol = vertColor.rgb;
	vec3 coreCol = gFx.gParams[1].rgb;

	float shape = 0.0;
	float glow = 0.0;

	if(style == 0)
	{
		// Magic: 4-point star diamond + petal wave flare
		float starR = 0.72 + 0.16 * pow(abs(cos(th * 2.0)), 2.5);
		float d = abs(r - starR);
		shape = smoothstep(0.038 + aa, 0.005, d);
		glow = exp(-d * 18.0) * 0.55;
		// Thin inner counter-rotated diamond
		float dDia = abs((abs(p.x) + abs(p.y)) * 0.707 - 0.56);
		shape = max(shape, smoothstep(0.025 + aa, 0.004, dDia) * 0.78);
	}
	else if(style == 1)
	{
		// Whirlwind: 3 broken asymmetrical wind-gust crescent blades
		float sector = mod(th, TAU / 3.0) / (TAU / 3.0);
		float bladeMask = smoothstep(0.05, 0.25, sector) * smoothstep(0.76, 0.52, sector);
		float radW = mix(0.62, 0.84, sector);
		float d = abs(r - radW);
		float w = 0.042 * sin(sector * PI);
		shape = smoothstep(w + aa, 0.004, d) * bladeMask;
		glow = exp(-d * 20.0) * 0.45 * bladeMask;
	}
	else if(style == 2)
	{
		// Rainbow: 6-petal prismatic lotus burst
		float sector = mod(th, TAU / 6.0) / (TAU / 6.0);
		float petalMask = sin(sector * PI);
		float d = abs(r - (0.72 + 0.10 * petalMask));
		shape = smoothstep(0.036 * petalMask + aa, 0.004, d);
		glow = exp(-d * 18.0) * 0.5 * petalMask;
		float hue = fract(th / TAU + prog * 0.6);
		mainCol = 0.52 + 0.48 * cos(TAU * (hue + vec3(0.0, 0.333, 0.667)));
		coreCol = mix(mainCol, vec3(1.0), 0.55);
	}
	else if(style == 3)
	{
		// Lightning: jagged polygon spark shock-ring
		float nSides = 12.0;
		float sIdx = floor(mod(th, TAU) / (TAU / nSides));
		float sNext = mod(sIdx + 1.0, nSides);
		float a0 = sIdx * TAU / nSides;
		float a1 = (sIdx + 1.0) * TAU / nSides;
		float r0 = 0.72 + (hash11(sIdx + seed) - 0.5) * 0.24;
		float r1 = 0.72 + (hash11(sNext + seed) - 0.5) * 0.24;
		float d = sdSegment(p, vec2(cos(a0), sin(a0)) * r0, vec2(cos(a1), sin(a1)) * r1);
		shape = smoothstep(0.028 + aa, 0.004, d);
		glow = exp(-d * 24.0) * 0.58;
	}
	else
	{
		// Tee grab: segmented reticle frame ticks
		float seg = mod(th + PI * 0.25, PI * 0.5) - PI * 0.25;
		float mask = smoothstep(0.18, 0.24, abs(seg));
		float d = abs(r - 0.76);
		shape = smoothstep(0.032 + aa, 0.005, d) * mask;
		glow = exp(-d * 20.0) * 0.5 * mask;
	}

	float energy = (shape + glow) * fade;
	float outA = clamp(energy * vertColor.a, 0.0, 1.0);
	vec3 rgb = (energy > 1e-4) ? clamp((coreCol * shape + mainCol * glow) * fade / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(rgb, outA);
}
