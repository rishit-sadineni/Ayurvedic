export const APPLE_SPRING = {
  type: 'spring',
  stiffness: 380,
  damping: 30,
  mass: 0.85,
};

export const BOUNCE_SPRING = {
  type: 'spring',
  stiffness: 460,
  damping: 22,
  mass: 0.75,
};

export const SHEET_SPRING = {
  type: 'spring',
  stiffness: 340,
  damping: 32,
};

export const STAGGER_CONTAINER = {
  hidden: { opacity: 0 },
  visible: {
    opacity: 1,
    transition: {
      staggerChildren: 0.05,
    },
  },
};

export const STAGGER_ITEM = {
  hidden: { opacity: 0, y: 14 },
  visible: {
    opacity: 1,
    y: 0,
    transition: APPLE_SPRING,
  },
};
