#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Sleek curved optical ribbon segment): gParams[0] = (core_sharp, aura_falloff, white_mix, 0.0)
// Mode 1 (Photon pulse / comet head orb):       gParams[0] = (core_pow, aura_falloff, white_mix, 1.0)
// Mode 2 (Pixel dust 4-point glint flare):      gParams[0] = (flare_sharp, core_pow, white_mix, 2.0)
// Mode 3 (Cyber trace forward chevron):         gParams[0] = (thickness, chev_scale, white_mix, 3.0)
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

void main()
{
	float mode = gFx.gParams[0].w;
	vec3 baseCol = vertColor.rgb;
	vec3 whiteCol = mix(baseCol, vec3(1.0), clamp(gFx.gParams[0].z, 0.0, 1.0));

	if(mode > 2.5)
	{
		// Cyber trace crisp directional '>' chevron
		vec2 p = texCoord * 2.0 - 1.0;
		float thick = max(gFx.gParams[0].x, 0.09);
		float s = max(gFx.gParams[0].y, 0.52);
		float aa = max(length(fwidth(p)), 0.018);

		// Forward V shape pointing toward +X: x = s*0.55 - abs(y)*0.95
		float armY = abs(p.y);
		float targetX = s * 0.45 - armY * 0.92;
		float dArm = abs(p.x - targetX) * 0.72;
		float mask = smoothstep(s * 0.92, s * 0.62, armY);
		float core = smoothstep(thick + aa, max(thick - aa, 0.0), dArm) * mask;
		float glow = exp(-dArm / max(thick * 2.0, 0.04)) * 0.55 * mask;
		float edgeFade = smoothstep(1.0, 0.68, max(abs(p.x), abs(p.y)));
		float energy = (core + glow) * edgeFade;
		vec3 rgb = (whiteCol * core + baseCol * glow) * edgeFade;
		vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
		return;
	}

	if(mode > 1.5)
	{
		// Pixel dust crisp 4-point optical glint
		vec2 p = texCoord * 2.0 - 1.0;
		float r = length(p);
		float sharp = max(gFx.gParams[0].x, 7.0);
		float corePow = max(gFx.gParams[0].y, 14.0);
		float cross = exp(-abs(p.x) * sharp) * exp(-abs(p.y) * 3.0)
		            + exp(-abs(p.y) * sharp) * exp(-abs(p.x) * 3.0);
		float dotCore = exp(-r * r * corePow);
		float halo = exp(-r * 3.4) * 0.38;
		float edgeFade = smoothstep(1.0, 0.32, r);
		float energy = (cross * 0.85 + dotCore + halo) * edgeFade;
		vec3 rgb = (whiteCol * (cross * 0.85 + dotCore) + baseCol * halo) * edgeFade;
		vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
		return;
	}

	if(mode > 0.5)
	{
		// Photon pulse / comet head glowing bead
		vec2 p = texCoord * 2.0 - 1.0;
		float r = length(p);
		float corePow = max(gFx.gParams[0].x, 10.0);
		float auraFall = max(gFx.gParams[0].y, 2.8);
		float edgeFade = smoothstep(1.0, 0.25, r);
		float core = exp(-r * r * corePow);
		float ring = exp(-abs(r - 0.42) * 8.0) * 0.22;
		float aura = exp(-r * auraFall) * 0.52;
		float energy = (core + ring + aura) * edgeFade;
		vec3 rgb = (whiteCol * (core + ring * 0.6) + baseCol * aura) * edgeFade;
		vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
		return;
	}

	// Mode 0: Crisp optical laser / comet / orbital filament ribbon
	float dY = abs(texCoord.y - 0.5) * 2.0;
	float coreSharp = max(gFx.gParams[0].x, 6.0);
	float auraFalloff = max(gFx.gParams[0].y, 2.0);
	float edgeY = smoothstep(1.0, 0.30, dY);

	float core = exp(-(dY * dY) * coreSharp);
	float aura = exp(-dY * auraFalloff) * 0.68 * edgeY;
	float energy = core + aura;
	vec3 rgb = whiteCol * core + baseCol * aura;
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
}
