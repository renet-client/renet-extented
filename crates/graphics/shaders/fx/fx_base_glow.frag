#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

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
	vec2 uv = texCoord * 2.0 - 1.0;
	float dist = length(uv);
	float falloff = max(gFx.gParams[0].x, 1.5);
	float intensity = gFx.gParams[0].y > 0.0 ? gFx.gParams[0].y : 1.0;
	float corePower = max(gFx.gParams[0].z, 1.2);
	float isRing = gFx.gParams[0].w;

	float shape = 0.0;
	if(isRing > 0.5)
	{
		float dRing = abs(dist - 0.78);
		float thickness = max(0.035, 0.09 / max(falloff * 0.35, 1.0));
		float rim = smoothstep(thickness, 0.0, dRing);
		float glow = exp(-dRing * falloff * 3.0) * smoothstep(1.0, 0.25, dist);
		shape = (rim * 0.9 + glow * 0.65) * intensity;
	}
	else
	{
		float edge = smoothstep(1.0, 0.04, dist);
		shape = exp(-dist * falloff) * edge * intensity;
	}

	float core = pow(clamp(shape, 0.0, 1.0), corePower);
	vec3 customTint = dot(gFx.gParams[1].rgb, vec3(1.0)) > 0.0 ? gFx.gParams[1].rgb : vec3(1.0);
	vec3 col = vertColor.rgb * customTint + vec3(core * 0.45);
	FragClr = vec4(col, clamp(shape * vertColor.a, 0.0, 1.0));
}
