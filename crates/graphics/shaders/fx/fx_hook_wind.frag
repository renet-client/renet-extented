#ifdef RENET_OPENGL
noperspective in vec2 texCoord;
noperspective in vec4 vertColor;
#else
layout(location = 0) noperspective in vec2 texCoord;
layout(location = 1) noperspective in vec4 vertColor;
#endif

// Mode 0 (Tip vortex):  gParams[0]=(time, charge, fade*opacity, eye_enabled), gParams[1]=(spin_speed, density, thickness, 0.0), gParams[2]=(angle, spin_dir, quad_ratio, 0)
// Mode 1 (Rope stream): gParams[0]=(u_hook, u_tee, dist_px, half_w_px),       gParams[1]=(time, spin_speed, flow_dir, 1.0),    gParams[2]=(density, thickness, scale, opacity)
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

void main()
{
	float mode = gFx.gParams[1].w;
	vec3 tint = vertColor.rgb;
	vec3 hotCol = mix(tint, vec3(1.0), 0.38);

	if(mode < 0.5)
	{
		float time = gFx.gParams[0].x;
		float charge = gFx.gParams[0].y;
		float vis = gFx.gParams[0].z;
		bool eyeOn = gFx.gParams[0].w > 0.5;
		float spinSpd = gFx.gParams[1].x;
		float thick = max(gFx.gParams[1].z, 0.25);
		float ang = gFx.gParams[2].x;
		float spinDir = gFx.gParams[2].y;
		float quadRatio = max(gFx.gParams[2].z, 1.5);

		vec2 p = (texCoord - 0.5) * 2.0 * quadRatio;
		float r = length(p);
		float th = atan(p.y, p.x);
		float fade = smoothstep(quadRatio, quadRatio * 0.45, r);

		float spiral1 = pow(0.5 + 0.5 * sin(th * 3.0 * spinDir - r * 5.4 + ang * 1.4), 2.4 / thick);
		float spiral2 = pow(0.5 + 0.5 * sin(th * 5.0 * spinDir - r * 7.8 + ang * 2.1 + 1.3), 3.0 / thick);
		float windMist = exp(-r * 1.15) * (0.28 + 0.45 * spiral1 + 0.32 * spiral2);
		float vortexBand = smoothstep(0.15, 0.48, r) * smoothstep(1.35, 0.55, r);

		float energy = windMist * 0.65 + (spiral1 * 0.65 + spiral2 * 0.45) * vortexBand;
		if(eyeOn)
		{
			float eyeR = mix(0.24, 0.38, charge);
			float eyeD = abs(r - eyeR);
			float eyeArc = smoothstep(0.05 * thick, 0.0, eyeD) * (0.55 + 0.45 * sin(th * 3.0 * spinDir + time * 8.0 * spinSpd));
			energy += eyeArc * 0.9;
		}

		float a = clamp(energy * vis * fade * vertColor.a, 0.0, 1.0);
		vec3 rgb = mix(tint, hotCol, clamp(energy * 0.5, 0.0, 1.0));
		FragClr = vec4(rgb, a);
		return;
	}

	float uHook = gFx.gParams[0].x;
	float uTee = gFx.gParams[0].y;
	float dist = max(gFx.gParams[0].z, 1.0);
	float halfW = max(gFx.gParams[0].w, 1.0);
	float totalLen = dist / max(uTee - uHook, 1e-4);

	float time = gFx.gParams[1].x;
	float spinSpd = gFx.gParams[1].y;
	float flow = gFx.gParams[1].z;
	float density = clamp(gFx.gParams[2].x, 0.25, 3.0);
	float thick = max(gFx.gParams[2].y, 0.25);
	float scale = max(gFx.gParams[2].z, 0.25);
	float opacity = gFx.gParams[2].w;

	vec2 p = vec2((texCoord.x - uHook) * totalLen, (texCoord.y - 0.5) * 2.0 * halfW);
	float aa = max(length(fwidth(p)), 0.75);
	float env = smoothstep(-2.0 * scale, 12.0 * scale, p.x) * smoothstep(dist + 2.0 * scale, dist - 18.0 * scale, p.x);
	float edgeY = smoothstep(halfW, halfW * 0.6, abs(p.y));

	float streamGlow = exp(-abs(p.y) / (8.5 * scale * thick)) * 0.36 * env;
	float coreLine = smoothstep(1.8 * scale * thick + aa, 0.2 * scale, abs(p.y)) * 0.55 * env;
	float ribbons = 0.0;

	int count = int(clamp(round(2.0 + density), 2.0, 5.0));
	for(int i = 0; i < 5; ++i)
	{
		if(i >= count)
			break;
		float fi = float(i);
		float ph = p.x * (TAU / (82.0 * scale)) - time * 9.0 * spinSpd * flow + fi * TAU / float(count);
		float wy = sin(ph) * (6.2 + fi * 1.4) * scale * env;
		float dRib = abs(p.y - wy);
		float wRib = (1.1 + 0.3 * cos(ph)) * scale * thick;
		float mask = smoothstep(wRib + aa, max(wRib - aa, 0.0), dRib) + exp(-dRib / (2.5 * scale)) * 0.35;
		ribbons += mask * (0.55 + 0.45 * sin(ph * 0.5 + time * 4.0)) * env;
	}

	// Head vortex cone
	float headDist = length(p);
	float headVortex = exp(-headDist / (11.0 * scale)) * 0.65;
	float headCore = exp(-(headDist * headDist) / max((4.5 * scale) * (4.5 * scale), 1.0)) * 0.85;

	float energy = (streamGlow + coreLine + ribbons * 0.65 + headVortex + headCore) * opacity * edgeY;
	float outA = clamp(energy * vertColor.a, 0.0, 1.0);
	vec3 rgb = mix(tint, hotCol, clamp(energy * 0.45, 0.0, 1.0));
	FragClr = vec4(rgb, outA);
}
