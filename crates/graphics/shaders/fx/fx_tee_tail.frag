#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Curved trail ribbon segment via draw_fx_freeform): gParams[0]=(core_sharpness, aura_falloff, white_mix, 0.0)
// Mode 1 (Twinkling cross-flare sparkle star):               gParams[0]=(flare_sharpness, core_pow, white_mix, 1.0)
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

	if(mode > 0.5)
	{
		vec2 p = texCoord * 2.0 - 1.0;
		float r = length(p);
		float sharp = max(gFx.gParams[0].x, 6.0);
		float cross = exp(-abs(p.x) * sharp) * exp(-abs(p.y) * 2.5)
		            + exp(-abs(p.y) * sharp) * exp(-abs(p.x) * 2.5);
		float dotCore = exp(-r * r * max(gFx.gParams[0].y, 12.0));
		float halo = exp(-r * 2.8) * 0.45;
		float edgeFade = smoothstep(1.0, 0.35, r);
		float energy = (cross * 0.72 + dotCore + halo) * edgeFade;
		vec3 rgb = whiteCol * (cross * 0.72 + dotCore) + baseCol * halo;
		vec3 outRgb = (energy > 1e-4) ? clamp((rgb * edgeFade) / energy, 0.0, 1.0) : vec3(0.0);
		FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
		return;
	}

	float dY = abs(texCoord.y - 0.5) * 2.0;
	float coreSharp = max(gFx.gParams[0].x, 4.0);
	float auraFalloff = max(gFx.gParams[0].y, 1.5);
	float edgeY = smoothstep(1.0, 0.35, dY);

	float core = exp(-(dY * dY) * coreSharp);
	float aura = exp(-dY * auraFalloff) * 0.72 * edgeY;
	float energy = core + aura;
	vec3 rgb = whiteCol * core + baseCol * aura;
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, clamp(energy * vertColor.a, 0.0, 1.0));
}
