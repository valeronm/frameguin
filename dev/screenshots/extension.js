// GNOME Shell refuses its screenshot interface to a script, and takes no
// clicks from one.

import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const NAME = 'io.github.valeronm.Frameguin.Screenshots';
const IFACE = `
<node>
  <interface name="${NAME}">
    <method name="Window">
      <arg type="s" name="title" direction="in"/>
      <arg type="s" name="path" direction="in"/>
    </method>
    <method name="Click">
      <arg type="s" name="title" direction="in"/>
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="fromBottom" direction="in"/>
    </method>
    <method name="Resize">
      <arg type="s" name="title" direction="in"/>
      <arg type="i" name="height" direction="in"/>
    </method>
    <method name="TrayMenu">
      <arg type="s" name="path" direction="in"/>
    </method>
  </interface>
</node>`;

// Long enough for the app to read the daemon and for a feed's tick to land.
const SETTLED_MS = 2500;
const APPEARS_MS = 10000;
const MARGIN = 10;

function sleep(ms) {
    return new Promise(resolve => GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
        resolve();
        return GLib.SOURCE_REMOVE;
    }));
}

async function appearing(what, find) {
    for (let waited = 0; waited < APPEARS_MS; waited += 100) {
        const found = find();
        if (found)
            return found;
        await sleep(100);
    }
    throw new Error(`${what} did not appear`);
}

function windowTitled(title) {
    return appearing(`the window "${title}"`, () =>
        global.display.list_all_windows().find(window => window.title === title));
}

// The shell writes the time into the PNG, which would make a picture whose
// pixels did not change a different file.
async function save(path, take) {
    const taken = Gio.MemoryOutputStream.new_resizable();
    await take(new Shell.Screenshot(), taken);
    taken.close(null);
    const pixbuf = GdkPixbuf.Pixbuf.new_from_stream(
        Gio.MemoryInputStream.new_from_bytes(taken.steal_as_bytes()), null);
    pixbuf.savev(path, 'png', [], []);
}

export default class Screenshots extends Extension {
    enable() {
        this._pointer = global.stage.get_context().get_backend().get_default_seat()
            .create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
        this._exported = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._exported.export(Gio.DBus.session, '/');
        this._name = Gio.DBus.session.own_name(NAME, Gio.BusNameOwnerFlags.NONE, null, null);
    }

    disable() {
        Gio.DBus.session.unown_name(this._name);
        this._exported.unexport();
        this._pointer = null;
    }

    WindowAsync([title, path], invocation) {
        this._answer(invocation, async () => {
            const window = await windowTitled(title);
            window.activate(global.get_current_time());
            await sleep(SETTLED_MS);
            await save(path, (shot, stream) => shot.screenshot_window(true, false, stream));
        });
    }

    ClickAsync([title, x, fromBottom], invocation) {
        this._answer(invocation, async () => {
            const window = await windowTitled(title);
            window.activate(global.get_current_time());
            await sleep(SETTLED_MS);
            const frame = window.get_frame_rect();
            this._moveTo(frame.x + x, frame.y + frame.height - fromBottom);
            await sleep(100);
            for (const state of [Clutter.ButtonState.PRESSED, Clutter.ButtonState.RELEASED]) {
                this._pointer.notify_button(
                    GLib.get_monotonic_time(), Clutter.BUTTON_PRIMARY, state);
                await sleep(100);
            }
            this._moveTo(0, global.stage.height - 1);
        });
    }

    ResizeAsync([title, height], invocation) {
        this._answer(invocation, async () => {
            const window = await windowTitled(title);
            const frame = window.get_frame_rect();
            window.move_resize_frame(true, frame.x, Main.panel.height + MARGIN, frame.width, height);
        });
    }

    TrayMenuAsync([path], invocation) {
        this._answer(invocation, async () => {
            const indicator = await appearing('the tray icon', () => {
                const role = Object.keys(Main.panel.statusArea)
                    .find(name => name.startsWith('appindicator-'));
                return Main.panel.statusArea[role];
            });
            for (const window of global.display.list_all_windows())
                window.minimize();
            indicator.menu.open();
            await sleep(SETTLED_MS);
            const box = indicator.menu.box;
            const [x, y] = box.get_transformed_position();
            const [width, height] = box.get_transformed_size();
            const left = Math.floor(x - MARGIN);
            const right = Math.min(Math.ceil(x + width + MARGIN), global.stage.width);
            await save(path, (shot, stream) => shot.screenshot_area(
                left, 0, right - left, Math.ceil(y + height + MARGIN), stream));
            indicator.menu.close();
        });
    }

    _moveTo(x, y) {
        this._pointer.notify_absolute_motion(GLib.get_monotonic_time(), x, y);
    }

    async _answer(invocation, act) {
        try {
            await act();
            invocation.return_value(null);
        } catch (e) {
            invocation.return_dbus_error(`${NAME}.Failed`, e.message);
        }
    }
}
