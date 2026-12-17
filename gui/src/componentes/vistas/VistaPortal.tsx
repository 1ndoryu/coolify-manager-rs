/*
 * [125A-5] VistaPortal — landing pública de vps.nakomi.studio.
 * Se rehizo contra la referencia real de relace.ai: Parabole, tokens exactos,
 * hero a dos columnas, imagen panorámica full-width con consola superpuesta,
 * secciones completas, testimonials, FAQ y footer CTA.
 */

import { useState } from "react";
import {
    BloquesPortal,
    CaracteristicasPortal,
    FaqPortal,
    HeroPortal,
    NavPortal,
    PiePortal,
    PlanesPortal,
    TestimoniosPortal,
    VisualesPortal,
} from "./VistaPortalSecciones";
import "../../estilos/portal.css";
import "../../estilos/portal-secciones.css";
import "../../estilos/portal-consola.css";

interface VistaPortalProps {
    onAbrirLogin: () => void;
}

export function VistaPortal({ onAbrirLogin }: VistaPortalProps) {
    const [faqAbierto, setFaqAbierto] = useState<number>(0);
    const alternarFaq = (indice: number) => setFaqAbierto((actual) => (actual === indice ? -1 : indice));

    return (
        <div className="vpsPortal">
            <NavPortal onAbrirLogin={onAbrirLogin} />
            <main id="top">
                <HeroPortal onAbrirLogin={onAbrirLogin} />
                <CaracteristicasPortal />
                <VisualesPortal />
                <BloquesPortal />
                <PlanesPortal onAbrirLogin={onAbrirLogin} />
                <TestimoniosPortal />
                <FaqPortal faqAbierto={faqAbierto} onToggle={alternarFaq} />
            </main>
            <PiePortal onAbrirLogin={onAbrirLogin} />
        </div>
    );
}
