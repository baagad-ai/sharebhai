import { lazy } from "react";

export const SecureFlow = lazy(() => import("./secure").then((m) => ({ default: m.SecureFlow })));
export const SecuredElsewhere = lazy(() => import("./secure").then((m) => ({ default: m.SecuredElsewhere })));
export const SecureDone = lazy(() => import("./SecureDone").then((m) => ({ default: m.SecureDone })));
export const ConnSheet = lazy(() => import("./connection").then((m) => ({ default: m.ConnSheet })));
export const PairView = lazy(() => import("./pair").then((m) => ({ default: m.PairView })));
