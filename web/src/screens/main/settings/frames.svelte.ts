// How many of Settings' dialogs are open: the focus goes to a button that came meanwhile only once they are closed.

class Frames {
  open = $state(0);
}

export const frames = new Frames();
