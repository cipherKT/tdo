import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Ui

BarWidget {
    id: root

    moduleName: "cipher.tdo"

    property int taskCount: 0

    // ------------------------------------------------------------
    // Inject bar information into the panel
    // ------------------------------------------------------------

    function injectPanel() {
        var target = panelLoader.item

        if (!target)
            return

        if ("bar" in target)
            target.bar = root.bar

        if ("settings" in target)
            target.settings = root.settings

        if ("anchorItem" in target)
            target.anchorItem = button

        if ("hostWidget" in target)
            target.hostWidget = root
    }

    // ------------------------------------------------------------
    // Panel control
    // ------------------------------------------------------------

    readonly property bool opened:
        panelLoader.item
            ? panelLoader.item.opened === true
            : false

    function open() {
        if (panelLoader.item && panelLoader.item.open)
            panelLoader.item.open()
    }

    function close() {
        if (panelLoader.item && panelLoader.item.close)
            panelLoader.item.close()
    }

    function togglePanel() {
        if (panelLoader.item && panelLoader.item.toggle)
            panelLoader.item.toggle()
    }

    // ------------------------------------------------------------
    // Bar geometry
    // ------------------------------------------------------------

    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    onBarChanged: injectPanel()
    onSettingsChanged: injectPanel()

    // ------------------------------------------------------------
    // Load popup panel
    // ------------------------------------------------------------

    Loader {
        id: panelLoader

        active: true

        source: Qt.resolvedUrl("TodoPanel.qml")

        visible: false

        onLoaded: {
            root.injectPanel()

            Qt.callLater(root.injectPanel)
        }
    }

    // ------------------------------------------------------------
    // Task count
    // ------------------------------------------------------------

    Process {
        id: taskProcess

        command: ["tdo", "--today"]

        stdout: StdioCollector {
            waitForEnd: true

            onStreamFinished: {
                try {
                    var result = JSON.parse(
                        String(text || "").trim()
                    )

                    root.taskCount =
                        Array.isArray(result)
                            ? result.filter(t => !t.done).length
                            : 0

                } catch (e) {
                    root.taskCount = 0

                    console.log(
                        "TDO JSON error:",
                        e
                    )
                }
            }
        }
    }

    Timer {
        interval: 5000

        running: true
        repeat: true

        onTriggered: {
            if (!taskProcess.running)
                taskProcess.running = true
        }
    }

    Component.onCompleted: {
        taskProcess.running = true
    }

    // ------------------------------------------------------------
    // Bar button
    // ------------------------------------------------------------

    WidgetButton {
        id: button

        anchors.fill: parent

        bar: root.bar

        text: "󰗡  " + root.taskCount

        labelVisible: true

        onPressed: function(b) {
            if (b === Qt.LeftButton) {
                root.togglePanel()
            }
        }
    }
}
