#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Divine beam + ground portal): gParams[0]=(progress 0..1, width_scale, pillar_h_px, half_w_px), gParams[1]=(time_s, env, 0, 0.0)
// Mode 1 (White flash cyber scanline):   gParams[0]=(progress 0..1, span_px, half_h_px, 0.0),          gParams[1]=(time_s, env, 0, 1.0)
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

const float TAU = 6.28318530718;

void main()
{
	float mode = gFx.gParams[1].w;
	vec3 baseCol = vertColor.rgb;
	vec3 midCol = mix(baseCol, vec3(1.0), 0.52);
	vec3 hotCol = mix(baseCol, vec3(1.0), 0.90);

	if(mode > 0.5)
	{
		// Futuristic laser scanline + wide vertical bloom + reticle ticks
		float p = clamp(gFx.gParams[0].x, 0.0, 1.0);
		float span = max(gFx.gParams[0].y, 8.0);
		float halfH = max(gFx.gParams[0].z, 4.0);
		float time = gFx.gParams[1].x;
		float env = gFx.gParams[1].y;

		vec2 q = vec2((texCoord.x - 0.5) * 2.0 * span * 1.45, (texCoord.y - 0.5) * 2.0 * halfH);
		float edgeX = smoothstep(span * 1.45, span * 0.72, abs(q.x));
		float edgeY = smoothstep(halfH, halfH * 0.45, abs(q.y));
		float xMask = smoothstep(span * 1.05, span * 0.75, abs(q.x));

		float coreY = exp(-(q.y * q.y) / 2.2) * xMask;
		float beamY = exp(-abs(q.y) / 4.2) * (0.75 + 0.25 * sin(q.x * 0.35 - time * 18.0));
		float pulseTick = smoothstep(2.5, 0.4, abs(abs(q.x) - span * 0.94)) * exp(-abs(q.y) / 6.0);
		float energy = (coreY * 1.1 + beamY * 0.65 + pulseTick * 0.8) * edgeX * edgeY * env;
		vec3 rgb = hotCol * coreY * 1.1 + midCol * (beamY * 0.65 + pulseTick * 0.8);
		vec3 outRgb = (energy > 1e-4) ? clamp((rgb * edgeX * edgeY * env) / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
		return;
	}

	float prog = clamp(gFx.gParams[0].x, 0.0, 1.0);
	float wScale = max(gFx.gParams[0].y, 0.1);
	float hPx = max(gFx.gParams[0].z, 100.0);
	float halfW = max(gFx.gParams[0].w, 20.0);
	float time = gFx.gParams[1].x;
	float env = gFx.gParams[1].y;

	// texCoord.y = 0 at top offscreen, 1 at bottom below ground portal (36 px margin below feet)
	float footPad = 48.0;
	vec2 p = vec2((texCoord.x - 0.5) * 2.0 * halfW, (texCoord.y - 1.0) * hPx + footPad);
	float aa = max(length(fwidth(p)), 0.85);
	float edgeX = smoothstep(halfW, halfW * 0.55, abs(p.x));
	float fadeBot = smoothstep(footPad - 4.0, -6.0, p.y);

	vec3 rgb = vec3(0.0);
	float energy = 0.0;

	// 1. Volumetric crepuscular god-ray pillar
	if(p.y < 22.0)
	{
		float rayMod = 0.72
		             + 0.18 * sin(p.x * 0.095 + sin(p.y * 0.008) * 1.5 - time * 1.8)
		             + 0.12 * cos(p.x * 0.21 + time * 2.6);
		float dX = abs(p.x) / wScale;
		float atmo = exp(-dX / 36.0) * 0.34 * rayMod;
		float midShaft = exp(-(dX * dX) / (26.0 * 26.0)) * 0.62 * rayMod;
		float coreShaft = exp(-(dX * dX) / (8.0 * 8.0)) * 0.92;
		float pillarBot = smoothstep(22.0, -8.0, p.y);

		// Two soft diagonal god-ray curtains fanning outward
		float diag1 = exp(-abs(p.x - p.y * 0.055 - 24.0 * wScale) / (11.0 * wScale)) * 0.24;
		float diag2 = exp(-abs(p.x + p.y * 0.055 + 24.0 * wScale) / (11.0 * wScale)) * 0.24;

		rgb += baseCol * ((atmo + diag1 + diag2) * pillarBot)
		     + midCol * (midShaft * pillarBot)
		     + hotCol * (coreShaft * pillarBot);
		energy += (atmo + midShaft + coreShaft + diag1 + diag2) * pillarBot;
	}

	// 2. Elliptical perspective ground portal & shockwaves centered at (0, 17)
	vec2 gp = vec2(p.x, (p.y - 17.0) / 0.36);
	float gr = length(gp);
	float gth = atan(gp.y, gp.x);
	float puddle = exp(-gr / 42.0) * 0.72;
	float ringR = mix(12.0, 96.0, pow(prog, 0.55));
	float dRing = abs(gr - ringR);
	float ringMask = smoothstep(2.4 + aa, 0.3, dRing) * 0.92 + exp(-dRing / 6.5) * 0.55;
	// Spinning celestial ticks on ground portal
	float ticks = (0.5 + 0.5 * cos(gth * 12.0 + time * 4.5)) * exp(-abs(gr - ringR * 0.68) / 3.5) * 0.65;

	rgb += baseCol * (puddle * 0.6) + hotCol * (ringMask + ticks);
	energy += puddle * 0.65 + ringMask + ticks;

	// Ground flash puddle at feet center
	float centerFlash = exp(-length(vec2(p.x, p.y - 4.0)) / 36.0) * 0.68;
	rgb += hotCol * centerFlash;
	energy += centerFlash * 0.75;

	float finalEnergy = energy * edgeX * fadeBot * env;
	float outA = clamp(finalEnergy * vertColor.a, 0.0, 1.0);
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
