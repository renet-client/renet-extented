#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// gParams[0]: (u_hook, u_tee, dist_px, half_w_px)
// gParams[1]: (thickness_px, intensity, time_s, 0.0)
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
	float uHook = gFx.gParams[0].x;
	float uTee = gFx.gParams[0].y;
	float dist = max(gFx.gParams[0].z, 1.0);
	float halfW = max(gFx.gParams[0].w, 1.0);
	float totalLen = dist / max(uTee - uHook, 1e-4);

	float thick = max(gFx.gParams[1].x, 1.0);
	float inten = max(gFx.gParams[1].y, 0.1);
	float time = gFx.gParams[1].z;

	vec2 p = vec2((texCoord.x - uHook) * totalLen, (texCoord.y - 0.5) * 2.0 * halfW);
	float aa = max(length(fwidth(p)), 0.7);
	float edgeY = smoothstep(halfW, halfW * 0.45, abs(p.y));
	float endX = smoothstep(-thick, thick * 1.4, p.x) * smoothstep(dist + thick, dist - thick * 1.4, p.x);

	float dY = abs(p.y);
	float shimmer = 0.88 + 0.12 * sin(p.x * 0.08 - time * 7.5);
	float outerAura = exp(-dY / max(thick * 1.15, 2.0)) * 0.55 * inten * shimmer;
	float innerGlow = exp(-(dY * dY) / max((thick * 0.48) * (thick * 0.48), 1.0)) * 0.85 * inten;
	float hotCore = smoothstep(thick * 0.28 + aa, 0.15, dY) * 0.72 * inten;

	// Smooth glow cap around hook tip (0,0)
	float rHead = length(p);
	float headHalo = exp(-rHead / max(thick * 1.45, 3.0)) * 0.45 * inten;

	vec3 baseCol = vertColor.rgb;
	vec3 whiteCol = mix(baseCol, vec3(1.0), 0.72);
	float energy = (outerAura + innerGlow + hotCore) * endX + headHalo;
	float outA = clamp(energy * edgeY * vertColor.a, 0.0, 1.0);
	vec3 rgb = (outerAura + headHalo) * endX * baseCol + (innerGlow + hotCore) * endX * whiteCol + headHalo * baseCol;
	vec3 outRgb = (energy > 1e-4) ? clamp(rgb / energy, 0.0, 1.0) : vec3(0.0);
	FragClr = vec4(outRgb, outA);
}
