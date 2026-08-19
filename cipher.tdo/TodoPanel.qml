import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Ui

Panel {
    id: root

    moduleName: "cipher.tdo"
    ipcTarget: "cipher.tdo"
    manageIpc: false

    property var anchorItem: null
    property var hostWidget: null

    readonly property var barIdentity:
        hostWidget || root

    property var tasks: []

    readonly property color contentForeground:
        bar
            ? bar.foreground
            : Color.foreground

    readonly property string contentFontFamily:
        bar
            ? bar.fontFamily
            : Style.font.family

    // ------------------------------------------------------------
    // Panel lifecycle
    // ------------------------------------------------------------

    function open() {
        refresh()

        root.controller.show()

        Qt.callLater(function() {
            if (root.opened)
                setCenterHoverRevealSuppressed(true)
        })
    }

    function close() {
        setCenterHoverRevealSuppressed(false)

        root.controller.hide()
    }

    function toggle() {
        if (root.opened)
            root.close()
        else
            root.open()
    }

    function switchPanel(direction) {
        if (
            root.bar &&
            typeof root.bar.switchPanelFrom === "function"
        ) {
            return root.bar.switchPanelFrom(
                root.barIdentity,
                direction
            )
        }

        return false
    }

    function setCenterHoverRevealSuppressed(value) {
        if (
            root.bar &&
            "centerHoverRevealSuppressed" in root.bar
        ) {
            root.bar.centerHoverRevealSuppressed = value
        }
    }

    // ------------------------------------------------------------
    // TDO data
    // ------------------------------------------------------------

    function refresh() {
        taskProcess.running = true
    }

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

                    root.tasks =
                        Array.isArray(result)
                            ? result
                            : []

                } catch (e) {
                    console.log(
                        "TDO panel JSON error:",
                        e
                    )

                    root.tasks = []
                }
            }
        }
    }

    // ------------------------------------------------------------
    // Actual Omarchy popup surface
    // ------------------------------------------------------------

    KeyboardPanel {
    id: panel

    anchorItem: root.anchorItem
    owner: root.barIdentity
    bar: root.bar

    open: root.opened
    centerOnBar: false

    contentWidth: panel.fittedContentWidth(560)

    // Give the popup a real initial height.
    // We can make this dynamic later.
    contentHeight: panel.fittedContentHeight(520)

    PanelKeyCatcher {
        id: keyCatcher

        anchors.fill: parent

        onCloseRequested: root.close()

        onTabRequested: function(direction) {
            root.switchPanel(direction)
        }

        Flickable {
            anchors.fill: parent

            contentWidth: width
            contentHeight: todoColumn.height

            clip: true

            Column {
                id: todoColumn

                width: parent.width
                height: implicitHeight

                spacing: Style.space(12)

                // ==========================================
                // HEADER
                // ==========================================

                Item {
                    width: parent.width
                    height: 58

                    Row {
                        anchors.centerIn: parent

                        spacing: Style.space(14)

                        Text {
                            text: "󰗡"

                            color: root.contentForeground

                            font.family: root.contentFontFamily
                            font.pixelSize: 34

                            anchors.verticalCenter:
                                parent.verticalCenter
                        }

                        Column {
                            anchors.verticalCenter:
                                parent.verticalCenter

                            spacing: 2

                            Text {
                                text: "TODO"

                                color: root.contentForeground

                                font.family:
                                    root.contentFontFamily

                                font.pixelSize: 28
                                font.bold: true
                            }

                            Text {
                                text: {
                                    var pending = root.tasks.filter(t => !t.done).length
                                    return pending +
                                        (pending === 1 ? " task" : " tasks") +
                                        " pending today"
                                }

                                color: root.contentForeground

                                opacity: 0.6

                                font.family:
                                    root.contentFontFamily

                                font.pixelSize:
                                    Style.font.bodySmall
                            }
                        }
                    }
                }

                // ==========================================
                // DATE
                // ==========================================

                Text {
                    width: parent.width

                    text: Qt.formatDate(
                        new Date(),
                        "dddd, dd MMMM yyyy"
                    )

                    horizontalAlignment:
                        Text.AlignHCenter

                    color: root.contentForeground

                    opacity: 0.7

                    font.family:
                        root.contentFontFamily

                    font.pixelSize:
                        Style.font.body
                }

                PanelSeparator {
                    foreground:
                        root.contentForeground
                }

                // ==========================================
                // TODAY
                // ==========================================

                Text {
                    text: "TODAY"

                    color: Color.accent

                    font.family:
                        root.contentFontFamily

                    font.pixelSize:
                        Style.font.bodySmall

                    font.bold: true

                    font.letterSpacing: 1
                }

                // ==========================================
                // TASK LIST
                // ==========================================

                ListView {
                    id: taskList

                    width: parent.width

                    // THIS IS THE IMPORTANT PART
                    height: 300

                    model: root.tasks

                    spacing: 6

                    clip: true

                    delegate: Rectangle {
                        id: taskDelegate

                        required property var modelData
                        required property int index

                        // Local mutable copy of done state so the UI can
                        // update optimistically before the next full refresh.
                        property bool taskDone: modelData.done === true

                        width: taskList.width

                        height: 58

                        radius:
                            Style.cornerRadius

                        color:
                            Qt.rgba(
                                root.contentForeground.r,
                                root.contentForeground.g,
                                root.contentForeground.b,
                                taskDone ? 0.02 : 0.04
                            )

                        opacity: taskDone ? 0.45 : 1.0

                        Behavior on opacity {
                            NumberAnimation { duration: 150 }
                        }

                        // ── Mark-done process ──────────────────────────────

                        Process {
                            id: markDoneProcess

                            command: ["tdo", "--mark-done", String(modelData.id)]

                            stdout: StdioCollector {
                                waitForEnd: true

                                onStreamFinished: {
                                    try {
                                        var res = JSON.parse(
                                            String(text || "").trim()
                                        )
                                        // Optimistic local update
                                        taskDelegate.taskDone = res.done === true
                                    } catch (_) {}

                                    // Full re-sync from DB
                                    root.refresh()
                                }
                            }
                        }

                        // ── Row layout ─────────────────────────────────────

                        Row {
                            anchors.fill: parent

                            anchors.leftMargin: 12
                            anchors.rightMargin: 12

                            spacing: 12

                            // Checkbox (interactive)
                            Item {
                                width: 24
                                height: parent.height

                                Text {
                                    // 󰄲 = checked box glyph, 󰄱 = empty box
                                    text: taskDelegate.taskDone ? "󰄲" : "󰄱"

                                    color:
                                        taskDelegate.taskDone
                                            ? root.contentForeground
                                            : Color.accent

                                    font.family:
                                        root.contentFontFamily

                                    font.pixelSize: 20

                                    anchors.centerIn: parent
                                }

                                MouseArea {
                                    anchors.fill: parent

                                    cursorShape: Qt.PointingHandCursor

                                    onClicked: {
                                        if (!markDoneProcess.running)
                                            markDoneProcess.running = true
                                    }
                                }
                            }

                            Column {
                                width:
                                    parent.width - 44

                                anchors.verticalCenter:
                                    parent.verticalCenter

                                spacing: 3

                                Text {
                                    text:
                                        modelData.name ||
                                        "Unnamed task"

                                    width: parent.width

                                    color:
                                        root.contentForeground

                                    font.family:
                                        root.contentFontFamily

                                    font.pixelSize:
                                        Style.font.body

                                    font.bold: true

                                    font.strikeout:
                                        taskDelegate.taskDone

                                    elide:
                                        Text.ElideRight
                                }

                                Text {
                                    text:
                                        (modelData.project || "") +
                                        (
                                            modelData.priority
                                                ? "   P" +
                                                  modelData.priority
                                                : ""
                                        )

                                    width: parent.width

                                    color:
                                        root.contentForeground

                                    opacity: 0.55

                                    font.family:
                                        root.contentFontFamily

                                    font.pixelSize:
                                        Style.font.bodySmall

                                    elide:
                                        Text.ElideRight
                                }
                            }
                        }
                    }

                    // Empty state — only shown when no pending tasks remain
                    Text {
                        anchors.centerIn: parent

                        visible:
                            root.tasks.filter(t => !t.done).length === 0

                        text: "󰄲  All done for today!"

                        color:
                            root.contentForeground

                        opacity: 0.6

                        font.family:
                            root.contentFontFamily

                        font.pixelSize:
                            Style.font.body
                    }
                }

                // ==========================================
                // FOOTER
                // ==========================================

                PanelSeparator {
                    foreground:
                        root.contentForeground
                }

                Text {
                    width: parent.width

                    text: {
                        var pending = root.tasks.filter(t => !t.done).length
                        return pending +
                            (pending === 1
                                ? " task pending"
                                : " tasks pending")
                    }

                    horizontalAlignment:
                        Text.AlignRight

                    color:
                        root.contentForeground

                    opacity: 0.5

                    font.family:
                        root.contentFontFamily

                    font.pixelSize:
                        Style.font.bodySmall
                }
            }
        }
    }
}

    Timer {
        interval: 5000

        running: root.opened

        repeat: true

        onTriggered: root.refresh()
    }
}
