#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Beam):         gParams[0]=(u_hook, u_tee, dist_px, half_w_px), gParams[1]=(time_s, laser_mode 0..3, norm_power, 0.0), gParams[2]=(inner.rgb, fade), gParams[3].w=0.0
// Mode 1 (Impact flare): gParams[0]=(time_s, laser_mode 0..3, fade, 0.0),       gParams[1]=(inner.rgb, ticks_head),                    gParams[3].w=1.0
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
	return 0.54 + 0.46 * cos(TAU * (fract(h) + vec3(0.0, 0.333, 0.667)));
}

void main()
{
	float shaderMode = gFx.gParams[3].w;

	if(shaderMode > 0.5)
	{
		// Impact point star, shock ring, and chromatic flash
		float time = gFx.gParams[0].x;
		int lMode = int(round(gFx.gParams[0].y));
		float fade = gFx.gParams[0].z;
		vec3 outerCol = vertColor.rgb;
		vec3 innerCol = gFx.gParams[1].rgb;
		float headTicks = gFx.gParams[1].w;

		if(lMode == 1)
			outerCol = spectrum(time * 0.55);

		vec2 p = (texCoord - 0.5) * 2.0;
		float r = length(p);
		float th = atan(p.y, p.x);
		float edgeFade = 1.0 - smoothstep(0.35, 1.0, r);

		float ringR = mix(0.26, 0.72, fract(headTicks * 0.08));
		float ring = exp(-abs(r - ringR) * 14.0) * 0.75;
		float star = exp(-r * 2.6) * pow(abs(cos((th - time * 2.5) * 2.0)), 8.0) * 0.95;
		float core = exp(-r * r * 18.0);
		float halo = exp(-r * 3.0) * 0.48;

		float energy = (ring + star + core + halo) * edgeFade * fade;
		vec3 rgb = mix(innerCol, vec3(1.0), 0.75) * (star + core) + outerCol * (ring + halo);
		vec3 outRgb = (energy > 1e-4) ? clamp((rgb * edgeFade * fade) / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
		return;
	}

	float uHook = gFx.gParams[0].x;
	float uTee = gFx.gParams[0].y;
	float dist = max(gFx.gParams[0].z, 1.0);
	float halfW = max(gFx.gParams[0].w, 1.0);
	float totalLen = dist / max(uTee - uHook, 1e-4);

	float time = gFx.gParams[1].x;
	int lMode = int(round(gFx.gParams[1].y));
	float normPow = clamp(gFx.gParams[1].z, 0.05, 2.0);
	vec3 innerCol = gFx.gParams[2].rgb;
	float fade = clamp(gFx.gParams[2].w, 0.0, 1.0);

	vec2 p = vec2((texCoord.x - uHook) * totalLen, (texCoord.y - 0.5) * 2.0 * halfW);
	float aa = max(length(fwidth(p)), 0.7);
	float edgeY = 1.0 - smoothstep(halfW * 0.45, halfW, abs(p.y));
	float endX = smoothstep(-2.0, 5.0, p.x) * (1.0 - smoothstep(dist - 5.0, dist + 2.0, p.x));

	vec3 outerCol = vertColor.rgb;
	if(lMode == 1) // Prism
	{
		float hue = time * 0.5 + p.x / 220.0 + abs(p.y) / max(halfW, 1.0) * 0.35;
		outerCol = spectrum(hue);
		innerCol = spectrum(hue + 0.16);
	}
	else if(lMode == 2) // Pulse
	{
		float wave = 0.74 + 0.26 * sin(time * 12.0 - p.x * 0.05);
		outerCol = mix(outerCol, vec3(0.20, 0.90, 1.0), 0.55) * wave;
	}

	float dY = abs(p.y);
	float bloomW = (5.0 + normPow * 4.0) * fade;
	float coreW = max(1.6 * fade, 0.35);
	float aura = exp(-dY / max(bloomW, 1.0)) * 0.58;
	float inner = exp(-(dY * dY) / max(coreW * coreW * 3.5, 0.8)) * 0.88;
	float core = (1.0 - smoothstep(0.1, coreW + aa, dY)) * 0.98;

	vec3 rgb = outerCol * aura + innerCol * inner + vec3(1.0) * core;
	float energy = aura + inner + core;

	if(lMode == 2) // Pulse double helical coils
	{
		float amp = (3.8 + normPow * 2.5) * fade;
		for(int c = 0; c < 2; ++c)
		{
			float ph = p.x * (TAU / 40.0) - time * 14.0 + float(c) * PI;
			float dCoil = abs(p.y - sin(ph) * amp);
			float coil = ((1.0 - smoothstep(0.1, 1.25 * fade + aa, dCoil)) + exp(-dCoil / 2.2) * 0.4) * (0.65 + 0.35 * cos(ph));
			rgb += vec3(0.85, 0.98, 1.0) * coil;
			energy += coil * 0.82;
		}
	}
	else if(lMode == 3) // Crystal diamond facets
	{
		float spacing = 42.0;
		float px = mod(p.x, spacing) - spacing * 0.5;
		float shimmer = 0.65 + 0.35 * sin(time * 9.0 + floor(p.x / spacing) * 1.85);
		float nR = (3.5 + 2.0 * shimmer) * fade * normPow;
		float dDia = abs(px) * 0.62 + abs(p.y) - nR;
		float facetFade = smoothstep(10.0, 28.0, p.x) * (1.0 - smoothstep(dist - 26.0, dist - 8.0, p.x));
		float diaMask = ((1.0 - smoothstep(-aa, aa, dDia)) + exp(-max(dDia, 0.0) / 2.5) * 0.5) * facetFade;
		rgb += vec3(1.0) * (diaMask * 1.1);
		energy += diaMask;
	}

	float finalEnergy = energy * edgeY * endX;
	float outA = clamp(finalEnergy * vertColor.a, 0.0, 1.0);
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
