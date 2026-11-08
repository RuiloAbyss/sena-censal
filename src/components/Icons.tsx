import React from "react";

interface IconProps {
  className?: string;
  title?: string;
}

/** Icono profesional de palomita rodeada de un círculo (SVG puro, sin emojis) */
export const CheckCircleIcon: React.FC<IconProps> = ({
  className = "w-4 h-4 text-emerald-400",
  title = "Descargado en base de datos local para la selección actual",
}) => (
  <svg
    className={`inline-block shrink-0 ${className}`}
    viewBox="0 0 24 24"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    aria-label={title}
  >
    <title>{title}</title>
    <circle
      cx="12"
      cy="12"
      r="9"
      stroke="currentColor"
      strokeWidth="2"
      className="opacity-90"
    />
    <path
      d="M8.5 12.5L10.8 14.8L15.5 9.5"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);

/** Icono vectorial de descarga hacia almacenamiento local */
export const DownloadIcon: React.FC<IconProps> = ({
  className = "w-3.5 h-3.5",
}) => (
  <svg
    className={`inline-block shrink-0 ${className}`}
    viewBox="0 0 24 24"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
  >
    <path
      d="M12 4V15M12 15L8 11M12 15L16 11"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <path
      d="M5 19H19"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
    />
  </svg>
);

/** Icono vectorial de flecha de despliegue para árbol SCIAN */
export const ChevronRightIcon: React.FC<{ expanded?: boolean; className?: string }> = ({
  expanded = false,
  className = "w-3.5 h-3.5",
}) => (
  <svg
    className={`inline-block shrink-0 transition-transform duration-150 ${
      expanded ? "rotate-90" : ""
    } ${className}`}
    viewBox="0 0 24 24"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
  >
    <path
      d="M9 6L15 12L9 18"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);